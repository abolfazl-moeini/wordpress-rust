"""Inputs for the WpOrg\\Requests classes (wp-includes/Requests/src); results come from the pinned PHP classes."""
import random

SCRIPT = 'harness/php/requests-golden.php'
NS = 'WpOrg\\Requests\\'
COUNTS = {}
SOURCES = {}


def register(cls, path, methods, count):
    for method in methods:
        name = f'{NS}{cls}::{method}'
        COUNTS[name] = count
        SOURCES[name] = f'wp-includes/Requests/src/{path}'


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode('utf-8', 'surrogateescape')).hex()}


def arr(pairs):
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


def obj(kind):
    return {'obj': kind}



NON_STRINGS = [None, True, False, 0, 5, -3, 1.5, seq([]), seq([hx('a')]), obj('plain'), obj('arrayaccess'), obj('traversable')]

IPV6 = ['::', '::1', '1::', '1::2', 'fe80::1', '2001:db8::ff00:42:8329', '2001:0db8:0000:0000:0000:ff00:0042:8329',
        '2001:db8:0:0:0:ff00:42:8329', '1:2:3:4:5:6:7:8', '1:2:3:4:5:6:7::', '::2:3:4:5:6:7:8', '1:2:3::5:6:7:8', '1::3:4:5:6:7:8',
        '0:0:0:0:0:0:0:0', '0:0:0:0:0:0:0:1', '1:0:0:0:0:0:0:0', '1:0:0:2:0:0:0:3', '0:0:1:0:0:0:0:3', '1:0:0:2:0:0:3:0', '0:1:0:1:0:1:0:1',
        '::ffff:192.0.2.1', '::192.0.2.1', '1:2:3:4:5:6:1.2.3.4', '1:2::5:6:1.2.3.4', '::1.2.3.4', '1.2.3.4', 'a.b', '::a.b.c.d',
        '1:2:3:4:5:6:7:8:9', '1:2:3:4:5:6:7:8::', '::1:2:3:4:5:6:7:8', '1:2:3:4:5::6:7:8', '1:2:3:4:5:6:7::8', '1:2:3:4:5:6::7:8',
        '1::2::3', ':::', '::::', '', ':', '1', 'zzzz::1', 'gggg:1:2:3:4:5:6:7', '12345::1', '12345:1:2:3:4:5:6:7', '00001:2:3:4:5:6:7:8',
        '0001:0002:0003:0004:0005:0006:0007:0008', 'ABCD:EF01:2345:6789:ABCD:EF01:2345:6789', 'AbCd::1', 'FFFF:0:0:0:0:0:0:0',
        '1:2:3:4:5:6:256.1.1.1', '1:2:3:4:5:6:01.2.3.4', '1:2:3:4:5:6:1.2.3', '1:2:3:4:5:6:1.2.3.4.5', '1:2:3:4:5:6:-1.2.3.4',
        '1:2:3:4:5:6:1.2.3.04', '1:2:3:4:5:6:1.2.3.+4', '1:2:3:4:5:6:1.2.3. 4', '1:2:3:4:5:6:1.2.3.4e0', '1:2:3:4:5:6:1.2.3.', '1:2:3:4:5:6:1.2.3.0',
        '1:2:3:4:5:6:255.255.255.255', ' 1::2', '1::2 ', '1::\n', '+1::2', '-1::2', '0x1::2', '1:2:3:4:5:6:7:0000', '1:2:3:4:5:6:7:00000',
        '0:0:0:0:0:0:0:ffff', '00:00:00:00:00:00:00:00', '1:002:3:4:5:6:7:8', '1:02:3:4:5:6:7:8', '1:a0:3:4:5:6:7:8', '1:00a:3:4:5:6:7:8',
        '::0', '0::', '0::0', '0:0::0:0', '1:0::1', '1::0:1', '0:0:1::', '::1:0:0', '1:0:0::', 'fe80:0:0:0:1:0:0:1', '1:0:0:1:0:0:0:1',
        '1:0000:0000:1:0000:0000:0000:1', '2001:db8::', '::ffff:0:0', '64:ff9b::192.0.2.33', '::ffff:1.2.3.4:5']


def mixed(rng, pool, count, non_strings=True):
    out = []
    for i in range(count):
        if non_strings and i % 9 == 4:
            out.append(rng.choice(NON_STRINGS + [obj('stringable')]))
        else:
            out.append(hx(pool[i % len(pool)]) if i < len(pool) else hx(rng.choice(pool)))
    return out


register('Ipv6', 'Ipv6.php', ['uncompress', 'compress', 'check_ipv6'], 160)
register('Utility\\InputValidator', 'Utility/InputValidator.php',
         ['is_string_or_stringable', 'is_numeric_array_key', 'is_stringable_object', 'has_array_access', 'is_iterable', 'is_curl_handle'], 48)
register('Ssl', 'Ssl.php', ['verify_reference_name', 'match_domain', 'verify_certificate'], 192)
register('Port', 'Port.php', ['get'], 48)
DICT_METHODS = ['__construct', 'offsetExists', 'offsetGet', 'offsetSet', 'offsetUnset', 'getIterator', 'getAll']
register('Utility\\CaseInsensitiveDictionary', 'Utility/CaseInsensitiveDictionary.php', DICT_METHODS, 96)
HEADERS_METHODS = ['offsetGet', 'offsetSet', 'getValues', 'flatten', 'getIterator']
register('Response\\Headers', 'Response/Headers.php', HEADERS_METHODS, 96)
IRI_METHODS = ['__construct', '__toString', '__set', '__get', '__isset', '__unset', '__wakeup', 'absolutize', 'get_authority', 'get_iauthority',
               'get_iri', 'get_uri', 'is_valid', 'parse_iri', 'remove_dot_segments', 'remove_iunreserved_percent_encoded',
               'replace_invalid_with_pct_encoding', 'scheme_normalization', 'set_authority', 'set_fragment', 'set_host', 'set_iri', 'set_path',
               'set_port', 'set_query', 'set_scheme', 'set_userinfo', 'to_uri']
register('Iri', 'Iri.php', IRI_METHODS, 128)
register('IdnaEncoder', 'IdnaEncoder.php', ['encode', 'to_ascii', 'is_ascii', 'nameprep', 'utf8_to_codepoints', 'punycode_encode', 'digit_to_char', 'adapt'], 160)
register('Hooks', 'Hooks.php', ['register', 'dispatch', '__wakeup'], 96)
register('Auth\\Basic', 'Auth/Basic.php', ['__construct', 'register', 'fsockopen_header', 'getAuthString'], 96)
register('Proxy\\Http', 'Proxy/Http.php', ['__construct', 'register', 'fsockopen_remote_socket', 'fsockopen_remote_host_path', 'fsockopen_header', 'get_auth_string'], 96)
register('Exception', 'Exception.php', ['__construct', 'getData', 'getType'], 64)
register('Exception\\Http', 'Exception/Http.php', ['__construct', 'getReason', 'get_class'], 128)
register('Exception\\Http\\StatusUnknown', 'Exception/Http/StatusUnknown.php', ['__construct'], 64)
register('Exception\\Transport\\Curl', 'Exception/Transport/Curl.php', ['__construct', 'getReason'], 64)
register('Exception\\ArgumentCount', 'Exception/ArgumentCount.php', ['create'], 32)
register('Exception\\InvalidArgument', 'Exception/InvalidArgument.php', ['create'], 48)
register('Response', 'Response.php', ['__construct', 'is_redirect', 'throw_for_status', 'decode_body'], 96)
COOKIE_METHODS = ['__construct', '__toString', 'is_expired', 'uri_matches', 'domain_matches', 'path_matches', 'normalize', 'normalize_attribute', 'format_for_header',
                  'format_for_set_cookie', 'parse', 'parse_from_headers']
register('Cookie', 'Cookie.php', COOKIE_METHODS, 128)
register('Cookie\\Jar', 'Cookie/Jar.php', ['__construct', 'normalize_cookie', 'offsetExists', 'offsetGet', 'offsetSet', 'offsetUnset', 'getIterator', 'register', 'before_request',
                                            'before_redirect_check'], 96)
register('Session', 'Session.php', ['__construct', '__get', '__set', '__isset', '__unset', '__wakeup', 'merge_request'], 96)
register('Requests', 'Requests.php', ['flatten', 'decode_chunked', 'decompress', 'compatible_gzinflate', 'parse_response'], 128)
for _m in ['uncompress', 'compress', 'check_ipv6', 'checkIPv6']:
    COUNTS[f'SimplePie\\Net\\IPv6::{_m}'] = 160
    SOURCES[f'SimplePie\\Net\\IPv6::{_m}'] = 'wp-includes/SimplePie/src/Net/IPv6.php'
register('Utility\\FilteredIterator', 'Utility/FilteredIterator.php', ['__construct', '__unserialize', '__wakeup', 'current', 'unserialize'], 64)
MISC_FUNCS = ['absolutize_url', 'parse_url', 'compress_parse_url', 'normalize_url', 'fix_protocol', 'array_merge_recursive', 'element_implode', 'atom_10_content_construct_type',
              'is_isegment_nz_nc', 'url_remove_credentials', 'encoding', 'codepoint_to_utf8', 'is_remote_uri', 'space_separated_tokens', 'strip_comments', 'time_hms', 'uncomment_rfc822', 'atom_03_construct_type', 'atom_10_construct_type',
              'parse_mime', 'percent_encoding_normalization', 'parse_str', 'windows_1252_to_utf8']
for _m in MISC_FUNCS:
    COUNTS[f'SimplePie\\Misc::{_m}'] = 128
    SOURCES[f'SimplePie\\Misc::{_m}'] = 'wp-includes/SimplePie/src/Misc.php'
SP_IRI_METHODS = ['__construct', '__toString', '__set', '__get', '__isset', '__unset', 'absolutize', 'get_authority', 'get_iauthority', 'get_iri', 'get_uri', 'is_valid',
                  'parse_iri', 'remove_dot_segments', 'remove_iunreserved_percent_encoded', 'replace_invalid_with_pct_encoding', 'scheme_normalization', 'set_authority',
                  'set_fragment', 'set_host', 'set_iri', 'set_path', 'set_port', 'set_query', 'set_scheme', 'set_userinfo', 'to_uri']
for _m in SP_IRI_METHODS:
    COUNTS[f'SimplePie\\IRI::{_m}'] = 128
    SOURCES[f'SimplePie\\IRI::{_m}'] = 'wp-includes/SimplePie/src/IRI.php'
GETID3_FUNCS = ['BigEndian2Int', 'LittleEndian2Int', 'BigEndian2String', 'LittleEndian2String', 'CastAsInt', 'trunc', 'intValueSupported',
                'iconv_fallback_int_utf8', 'iconv_fallback_iso88591_utf8', 'iconv_fallback_iso88591_utf16be', 'iconv_fallback_iso88591_utf16le',
                'iconv_fallback_iso88591_utf16', 'iconv_fallback_utf8_iso88591', 'iconv_fallback_utf8_utf16be', 'iconv_fallback_utf8_utf16le',
                'iconv_fallback_utf8_utf16', 'iconv_fallback_utf16be_utf8', 'iconv_fallback_utf16le_utf8', 'iconv_fallback_utf16be_iso88591',
                'iconv_fallback_utf16le_iso88591', 'iconv_fallback_utf16_iso88591', 'iconv_fallback_utf16_utf8',
                'Bin2Dec', 'Dec2Bin', 'Bin2String', 'BigEndian2Bin', 'LittleEndian2Bin', 'SafeDiv', 'DecimalizeFraction', 'DecimalBinary2Float', 'FixedPoint8_8',
                'FixedPoint16_16', 'FixedPoint2_30', 'DateMac2Unix', 'PlaytimeString', 'RGADnameLookup', 'RGADoriginatorLookup', 'RGADadjustmentLookup',
                'RGADgainString', 'RGADamplitude2dB', 'trimNullByte', 'ImageExtFromMime', 'BigEndian2Float', 'LittleEndian2Float', 'ksort_recursive', 'safe_inc',
                'array_max', 'array_min', 'array_merge_clobber', 'array_merge_noclobber', 'flipped_array_merge_noclobber', 'CreateDeepArray', 'fileextension',
                'mb_basename', 'PrintHexBytes', 'MultiByteCharString2HTML', 'recursiveMultiByteCharString2HTML', 'Float2BinaryDecimal', 'NormalizeBinaryPoint',
                'Float2String']
for _m in GETID3_FUNCS:
    COUNTS[f'getid3_lib::{_m}'] = 192
    SOURCES[f'getid3_lib::{_m}'] = 'wp-includes/ID3/getid3.lib.php'
PHPMAILER_FUNCS = ['normalizeBreaks', 'stripTrailingWSP', 'stripTrailingBreaks', 'getLE', 'hasLineLongerThanMax', 'quotedString', 'isPermittedPath', 'isShellSafe',
                   'mb_pathinfo', '_mime_types', 'filenameToType', 'secureHeader', 'has8bitChars', 'headerLine', 'textLine', 'encodeQP', 'encodeQ', 'encodeString',
                   'hasMultiBytes', 'utf8CharBoundary', 'wrapText', 'base64EncodeWrapMB', 'encodeHeader', 'addrFormat', 'addrAppend', 'DKIM_QP', 'DKIM_HeaderC', 'DKIM_BodyC']
PHPMAILER_INSTANCE = {'secureHeader', 'has8bitChars', 'headerLine', 'textLine', 'encodeQP', 'encodeQ', 'encodeString', 'hasMultiBytes', 'utf8CharBoundary', 'wrapText',
                      'base64EncodeWrapMB', 'encodeHeader', 'addrFormat', 'addrAppend', 'DKIM_QP', 'DKIM_HeaderC', 'DKIM_BodyC'}
for _m in PHPMAILER_FUNCS:
    COUNTS[f'PHPMailer\\PHPMailer\\PHPMailer::{_m}'] = 192
    SOURCES[f'PHPMailer\\PHPMailer\\PHPMailer::{_m}'] = 'wp-includes/PHPMailer/PHPMailer.php'
MAILER_METHODS = ['isHTML', 'isSMTP', 'isMail', 'isSendmail', 'isQmail', 'parseSendmailPath', 'addAddress', 'addCC', 'addBCC', 'addReplyTo', 'addOrEnqueueAnAddress', 'addAnAddress',
                  'setFrom', 'getLastMessageID', 'validateAddress', 'idnSupported', 'punyencodeAddress', 'addressHasUnicodeLocalPart', 'anyAddressHasUnicodeLocalPart',
                  'needsSMTPUTF8', 'clearQueuedAddresses', 'clearAddresses', 'clearCCs', 'clearBCCs', 'clearReplyTos', 'clearAllRecipients', 'clearAttachments',
                  'clearCustomHeaders', 'clearCustomHeader', 'replaceCustomHeader', 'addCustomHeader', 'getCustomHeaders', 'getToAddresses', 'getCcAddresses',
                  'getBccAddresses', 'getReplyToAddresses', 'getAllRecipientAddresses', 'setError', 'isError', 'lang', 'setLanguage', 'getTranslations', 'validateEncoding',
                  'cidExists', 'inlineImageExists', 'attachmentExists', 'alternativeExists', 'setMessageType', 'getBoundary', 'endBoundary', 'set', 'setWordWrap',
                  'getAttachments', 'addAttachment', 'addStringAttachment', 'addEmbeddedImage', 'addStringEmbeddedImage',
                  '__construct', 'setLE', 'fileIsAccessible', 'isValidHost', 'serverHostname', 'setSMTPXclientAttribute', 'getSMTPXclientAttributes',
                  'sign', 'getBoundaries', 'getMailMIME', 'getSentMIMEMessage', 'encodeFile', 'attachAll', 'sanitiseDate', 'createHeader',
                  'decodeHeader', 'parseEmailString', 'parseSimplerAddresses', 'parseAddresses', 'html2text', 'msgHTML', 'getOAuth', 'doCallback', 'edebug',
                  'createBody', 'generateId', 'setBoundaries', 'rfcDate']
for _m in MAILER_METHODS:
    COUNTS[f'PHPMailer\\PHPMailer\\PHPMailer::{_m}'] = 192
    SOURCES[f'PHPMailer\\PHPMailer\\PHPMailer::{_m}'] = 'wp-includes/PHPMailer/PHPMailer.php'
FLV_CLASSES = {
    'AMFStream': ['__construct', 'readByte', 'readInt', 'readLong', 'readDouble', 'readUTF', 'readLongUTF', 'read', 'peekByte', 'peekInt', 'peekLong', 'peekDouble', 'peekUTF', 'peekLongUTF'],
    'AMFReader': ['__construct', 'readData', 'readDouble', 'readBoolean', 'readString', 'readObject', 'readMixedArray', 'readArray', 'readDate', 'readLongString', 'readXML', 'readTypedObject'],
    'AVCSequenceParameterSetReader': ['__construct', 'readData', 'skipBits', 'getBit', 'getBits', 'expGolombUe', 'expGolombSe', 'getWidth', 'getHeight'],
}
for _c, _ms in FLV_CLASSES.items():
    for _m in _ms:
        COUNTS[f'{_c}::{_m}'] = 192
        SOURCES[f'{_c}::{_m}'] = 'wp-includes/ID3/module.audio-video.flv.php'
PCLZIP_FUNCS = ['PclZipUtilPathReduction', 'PclZipUtilPathInclusion', 'PclZipUtilTranslateWinPath', 'PclZipUtilOptionText',
                'PclZip::errorCode', 'PclZip::errorName', 'PclZip::errorInfo', 'PclZip::privErrorLog', 'PclZip::privErrorReset', 'PclZip::__construct', 'PclZip::PclZip',
                'PclZip::privConvertHeader2FileInfo', 'PclZip::privOptionDefaultThreshold', 'PclZip::privCalculateStoredFilename']
for _f in PCLZIP_FUNCS:
    COUNTS[_f] = 192
    SOURCES[_f] = 'wp-admin/includes/class-pclzip.php'
GETID3_MODULES = {
    'getid3_ac3': ('module.audio.ac3.php', ['sampleRateCodeLookup', 'sampleRateCodeLookup2', 'serviceTypeLookup', 'audioCodingModeLookup', 'centerMixLevelLookup',
                                            'surroundMixLevelLookup', 'dolbySurroundModeLookup', 'channelsEnabledLookup', 'heavyCompression', 'roomTypeLookup',
                                            'frameSizeLookup', 'bitrateLookup', 'blocksPerSyncFrame']),
    'getid3_dts': ('module.audio.dts.php', ['bitrateLookup', 'sampleRateLookup', 'bitPerSampleLookup', 'numChannelsLookup', 'channelArrangementLookup', 'dialogNormalization']),
    'getid3_flac': ('module.audio.flac.php', ['metaBlockTypeLookup', 'applicationIDLookup', 'pictureTypeLookup', 'parseSTREAMINFOdata']),
    'getid3_ogg': ('module.audio.ogg.php', ['SpeexBandModeLookup', 'OggPageSegmentLength', 'get_quality_from_nominal_bitrate', 'TheoraColorSpace', 'TheoraPixelFormat']),
    'getid3_flv': ('module.audio-video.flv.php', ['audioFormatLookup', 'audioRateLookup', 'audioBitDepthLookup', 'videoCodecLookup']),
    'getid3_id3v2': ('module.tag.id3v2.php', ['LanguageLookup', 'ETCOEventLookup', 'SYTLContentTypeLookup', 'APICPictureTypeLookup', 'COMRReceivedAsLookup', 'RVA2ChannelTypeLookup',
                                              'FrameNameLongLookup', 'FrameNameShortLookup', 'TextEncodingTerminatorLookup', 'TextEncodingNameLookup', 'RemoveStringTerminator',
                                              'MakeUTF16emptyStringEmpty', 'IsValidID3v2FrameName', 'IsANumber', 'IsValidDateStampString', 'ID3v2HeaderLength',
                                              'ID3v22iTunesBrokenFrameName', 'LookupExtendedHeaderRestrictionsTagSizeLimits', 'LookupExtendedHeaderRestrictionsTextEncodings',
                                              'LookupExtendedHeaderRestrictionsTextFieldSize', 'LookupExtendedHeaderRestrictionsImageEncoding',
                                              'LookupExtendedHeaderRestrictionsImageSizeSize', 'LookupCurrencyUnits', 'LookupCurrencyCountry']),
    'getid3_mp3': ('module.audio.mp3.php', ['MPEGaudioVersionArray', 'MPEGaudioLayerArray', 'MPEGaudioBitrateArray', 'MPEGaudioFrequencyArray', 'MPEGaudioChannelModeArray',
                                            'MPEGaudioModeExtensionArray', 'MPEGaudioEmphasisArray', 'MPEGaudioHeaderBytesValid', 'MPEGaudioHeaderValid', 'MPEGaudioHeaderDecode',
                                            'MPEGaudioFrameLength', 'ClosestStandardMP3Bitrate', 'XingVBRidOffset', 'LAMEvbrMethodLookup', 'LAMEmiscStereoModeLookup',
                                            'LAMEmiscSourceSampleFrequencyLookup', 'LAMEsurroundInfoLookup', 'LAMEpresetUsedLookup']),
    'getid3_matroska': ('module.audio-video.matroska.php', ['TargetTypeValue', 'BlockLacingType', 'CodecIDtoCommonName', 'displayUnit']),
    'getid3_riff': ('module.audio-video.riff.php', ['waveSNDMtagLookup', 'wFormatTagLookup', 'fourccLookup', 'parseWAVEFORMATex', 'ParseBITMAPINFOHEADER', 'ParseDIVXTAG', 'parseComments']),
    'getid3_asf': ('module.audio-video.asf.php', ['codecListObjectTypeLookup', 'KnownGUIDs', 'GUIDname', 'ASFIndexObjectIndexTypeLookup', 'GUIDtoBytestring', 'BytestringToGUID',
                                                  'FILETIMEtoUNIXtime', 'WMpictureTypeLookup', 'metadataLibraryObjectDataTypeLookup', 'TrimTerm']),
    'getid3_quicktime': ('module.audio-video.quicktime.php', ['QuicktimeLanguageLookup', 'QuicktimeVideoCodecLookup', 'QuicktimeAudioCodecLookup', 'QuicktimeDCOMLookup', 'QuicktimeColorNameLookup',
                                                              'QuicktimeSTIKLookup', 'QuicktimeIODSaudioProfileName', 'QuicktimeIODSvideoProfileName', 'QuicktimeContentRatingLookup',
                                                              'QuicktimeStoreAccountTypeLookup', 'QuicktimeStoreFrontCodeLookup']),
    'getID3': ('getid3.php', ['GetFileFormatArray', 'GetFileFormat']),
    'getid3_id3v1': ('module.tag.id3v1.php', ['cutfield', 'ArrayOfGenres', 'LookupGenreName', 'LookupGenreID', 'StandardiseID3v1GenreName', 'GenerateID3v1Tag']),
}
for _c, (_f, _ms) in GETID3_MODULES.items():
    for _m in _ms:
        COUNTS[f'{_c}::{_m}'] = 192
        SOURCES[f'{_c}::{_m}'] = 'wp-includes/ID3/' + _f
MAIL_EXTRA = ['PHPMailer\\PHPMailer\\POP3::setError', 'PHPMailer\\PHPMailer\\POP3::getErrors', 'PHPMailer\\PHPMailer\\POP3::checkResponse', 'PHPMailer\\PHPMailer\\POP3::catchWarning',
              'PHPMailer\\PHPMailer\\POP3::stripControls', 'PHPMailer\\PHPMailer\\DSNConfigurator::mailer', 'PHPMailer\\PHPMailer\\DSNConfigurator::configure', 'PHPMailer\\PHPMailer\\DSNConfigurator::parseDSN',
              'PHPMailer\\PHPMailer\\DSNConfigurator::applyConfig', 'PHPMailer\\PHPMailer\\DSNConfigurator::configureSMTP', 'PHPMailer\\PHPMailer\\DSNConfigurator::configureOptions',
              'PHPMailer\\PHPMailer\\DSNConfigurator::parseUrl', 'PHPMailer\\PHPMailer\\Exception::errorMessage']
for _m in MAIL_EXTRA:
    COUNTS[_m] = 192
    SOURCES[_m] = 'wp-includes/PHPMailer/' + _m.split('\\')[2].split('::')[0] + '.php'
SP_OBJ = {
    'SimplePie\\XML\\Declaration\\Parser': ('XML/Declaration/Parser.php', 'xmldecl', ['__construct', 'before_version_name', 'encoding_equals', 'encoding_name', 'encoding_value', 'get_value',
                                                                           'has_data', 'parse', 'skip_whitespace', 'standalone_equals', 'standalone_name', 'standalone_value',
                                                                           'version_equals', 'version_name', 'version_value']),
    'SimplePie\\HTTP\\Parser': ('HTTP/Parser.php', 'httpparser', ['__construct', 'add_header', 'body', 'chunked', 'has_data', 'http_version', 'is_linear_whitespace', 'linear_whitespace',
                                                                'name', 'new_line', 'parse', 'prepareHeaders', 'quote', 'quote_char', 'quote_escaped', 'reason', 'replace_header',
                                                                'status', 'value', 'value_char']),
    'SimplePie\\Gzdecode': ('Gzdecode.php', 'gzdecode', ['__construct', '__set', 'parse']),
    'SimplePie\\Content\\Type\\Sniffer': ('Content/Type/Sniffer.php', 'sniffer', ['__construct', 'feed_or_html', 'get_type', 'image', 'text_or_binary', 'unknown']),
}
for _cls, (_path, _kind, _methods) in SP_OBJ.items():
    for _m in _methods:
        COUNTS[f'{_cls}::{_m}'] = 128
        SOURCES[f'{_cls}::{_m}'] = f'wp-includes/SimplePie/src/{_path}'
VALUE_CLASSES = {
    'Author': ('Author.php', ['__construct', '__toString', 'get_name', 'get_link', 'get_email']),
    'Category': ('Category.php', ['__construct', '__toString', 'get_term', 'get_scheme', 'get_label', 'get_type']),
    'Caption': ('Caption.php', ['__construct', '__toString', 'get_endtime', 'get_language', 'get_starttime', 'get_text', 'get_type']),
    'Credit': ('Credit.php', ['__construct', '__toString', 'get_role', 'get_scheme', 'get_name']),
    'Copyright': ('Copyright.php', ['__construct', '__toString', 'get_url', 'get_attribution']),
    'Rating': ('Rating.php', ['__construct', '__toString', 'get_scheme', 'get_value']),
    'Restriction': ('Restriction.php', ['__construct', '__toString', 'get_relationship', 'get_type', 'get_value']),
}
for _cls, (_path, _methods) in VALUE_CLASSES.items():
    for _m in _methods:
        COUNTS[f'SimplePie\\{_cls}::{_m}'] = 64
        SOURCES[f'SimplePie\\{_cls}::{_m}'] = f'wp-includes/SimplePie/src/{_path}'
IXR_CLASSES = {
    'IXR_Value': ('class-IXR-value.php', ['__construct', 'IXR_Value', 'calculateType', 'getXml', 'isStruct']),
    'IXR_Base64': ('class-IXR-base64.php', ['__construct', 'IXR_Base64', 'getXml']),
    'IXR_Error': ('class-IXR-error.php', ['__construct', 'IXR_Error', 'getXml']),
    'IXR_Date': ('class-IXR-date.php', ['__construct', 'IXR_Date', 'parseTimestamp', 'parseIso', 'getIso', 'getXml', 'getTimestamp']),
    'IXR_Request': ('class-IXR-request.php', ['__construct', 'IXR_Request', 'getLength', 'getXml']),
    'IXR_Message': ('class-IXR-message.php', ['__construct', 'IXR_Message', 'parse', 'tag_open', 'cdata', 'tag_close']),
}
for _cls, (_path, _methods) in IXR_CLASSES.items():
    for _m in _methods:
        COUNTS[f'{_cls}::{_m}'] = 128
        SOURCES[f'{_cls}::{_m}'] = f'wp-includes/IXR/{_path}'
URI_CLASS = 'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri'
URI_METHODS = ['__construct', '__toString', 'getScheme', 'getAuthority', 'getUserInfo', 'getHost', 'getPort', 'getPath', 'getQuery', 'getFragment', 'withScheme', 'withUserInfo', 'withHost',
               'withPort', 'withPath', 'withQuery', 'withFragment', 'createUriString', 'isNonStandardPort', 'filterPort', 'filterPath', 'filterQueryAndFragment', 'rawurlencodeMatchZero']
for _m in URI_METHODS:
    COUNTS[f'{URI_CLASS}::{_m}'] = 128
    SOURCES[f'{URI_CLASS}::{_m}'] = 'wp-includes/php-ai-client/third-party/Nyholm/Psr7/Uri.php'
PSR7_NS = 'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\'
PSR7_CLASSES = {
    'MessageTrait': ('MessageTrait.php', ['getProtocolVersion', 'withProtocolVersion', 'getHeaders', 'hasHeader', 'getHeader', 'getHeaderLine', 'withHeader', 'withAddedHeader', 'withoutHeader',
                                          'getBody', 'withBody', 'setHeaders', 'validateAndTrimHeader']),
    'RequestTrait': ('RequestTrait.php', ['getRequestTarget', 'withRequestTarget', 'getMethod', 'withMethod', 'getUri', 'withUri', 'updateHostFromUri']),
    'Request': ('Request.php', ['__construct']),
    'Response': ('Response.php', ['__construct', 'getStatusCode', 'getReasonPhrase', 'withStatus']),
}
for _cls, (_path, _methods) in PSR7_CLASSES.items():
    for _m in _methods:
        COUNTS[f'{PSR7_NS}{_cls}::{_m}'] = 128
        SOURCES[f'{PSR7_NS}{_cls}::{_m}'] = f'wp-includes/php-ai-client/third-party/Nyholm/Psr7/{_path}'
PSR7_EXTRA_CLASSES = {
    'ServerRequest': ('ServerRequest.php', [
        '__construct', 'getServerParams', 'getUploadedFiles', 'withUploadedFiles',
        'getCookieParams', 'withCookieParams', 'getQueryParams', 'withQueryParams',
        'getParsedBody', 'withParsedBody', 'getAttributes', 'getAttribute',
        'withAttribute', 'withoutAttribute',
    ]),
    'Stream': ('Stream.php', [
        '__construct', 'create', '__destruct', 'close', 'detach', 'getUri',
        'getSize', 'tell', 'eof', 'isSeekable', 'seek', 'rewind', 'isWritable',
        'write', 'isReadable', 'read', 'getContents', 'getMetadata', 'openZvalStream',
    ]),
    'StreamTrait': ('StreamTrait.php', ['__toString']),
    'UploadedFile': ('UploadedFile.php', [
        '__construct', 'validateActive', 'getStream', 'moveTo',
        'getSize', 'getError', 'getClientFilename', 'getClientMediaType',
    ]),
    'Factory\\Psr17Factory': ('Factory/Psr17Factory.php', [
        'createRequest', 'createResponse', 'createServerRequest', 'createStream',
        'createStreamFromFile', 'createStreamFromResource', 'createUploadedFile', 'createUri',
    ]),
}
for _cls, (_path, _methods) in PSR7_EXTRA_CLASSES.items():
    for _m in _methods:
        COUNTS[f'{PSR7_NS}{_cls}::{_m}'] = 128
        SOURCES[f'{PSR7_NS}{_cls}::{_m}'] = f'wp-includes/php-ai-client/third-party/Nyholm/Psr7/{_path}'
SP_ENCLOSURE_CLASS = 'SimplePie\\Enclosure'
SP_ENCLOSURE_METHODS = [
    '__construct', '__toString', 'get_bitrate', 'get_caption', 'get_captions',
    'get_category', 'get_categories', 'get_channels', 'get_copyright', 'get_credit',
    'get_credits', 'get_description', 'get_duration', 'get_expression', 'get_extension',
    'get_framerate', 'get_handler', 'get_hash', 'get_hashes', 'get_height', 'get_language',
    'get_keyword', 'get_keywords', 'get_length', 'get_link', 'get_medium', 'get_player',
    'get_rating', 'get_ratings', 'get_restriction', 'get_restrictions', 'get_sampling_rate',
    'get_size', 'get_thumbnail', 'get_thumbnails', 'get_title', 'get_type', 'get_width',
    'native_embed', 'embed', 'get_real_type',
]
for _m in SP_ENCLOSURE_METHODS:
    COUNTS[f'{SP_ENCLOSURE_CLASS}::{_m}'] = 128
    SOURCES[f'{SP_ENCLOSURE_CLASS}::{_m}'] = 'wp-includes/SimplePie/src/Enclosure.php'
AI_NS = 'WordPress\\AiClient\\'
AI_COMMON_ENUM_METHODS = [
    '__construct', '__get', '__set', 'from', 'tryFrom', 'cases', 'equals', 'is',
    'getValues', 'isValidValue', 'getInstance', 'getConstants', 'determineClassEnumerations',
    '__call', '__callStatic', 'camelCaseToConstant', '__toString', 'jsonSerialize',
]
AI_COMMON_DTO_METHODS = [
    'validateFromArrayData', 'isArrayShape', 'jsonSerialize', 'convertEmptyArraysToObjects',
]
AI_EXTRA_METHODS = {
    f'{AI_NS}Common\\AbstractEnum': ('Common/AbstractEnum.php', AI_COMMON_ENUM_METHODS),
    f'{AI_NS}Common\\AbstractDataTransferObject': ('Common/AbstractDataTransferObject.php', AI_COMMON_DTO_METHODS),
    f'{AI_NS}Common\\Exception\\TokenLimitReachedException': ('Common/Exception/TokenLimitReachedException.php', ['__construct', 'getMaxTokens']),
    f'{AI_NS}Providers\\Http\\Enums\\HttpMethodEnum': ('Providers/Http/Enums/HttpMethodEnum.php', ['isIdempotent', 'hasBody']),
    f'{AI_NS}Providers\\Http\\Enums\\RequestAuthenticationMethod': ('Providers/Http/Enums/RequestAuthenticationMethod.php', ['getImplementationClass']),
    f'{AI_NS}Providers\\Models\\Enums\\OptionEnum': ('Providers/Models/Enums/OptionEnum.php', ['determineClassEnumerations']),
    f'{AI_NS}Tools\\DTO\\FunctionDeclaration': ('Tools/DTO/FunctionDeclaration.php', ['__construct', 'getName', 'getDescription', 'getParameters', 'getJsonSchema', 'toArray', 'fromArray']),
    f'{AI_NS}Tools\\DTO\\FunctionCall': ('Tools/DTO/FunctionCall.php', ['__construct', 'getId', 'getName', 'getArgs', 'getJsonSchema', 'toArray', 'fromArray']),
    f'{AI_NS}Tools\\DTO\\FunctionResponse': ('Tools/DTO/FunctionResponse.php', ['__construct', 'getId', 'getName', 'getResponse', 'getJsonSchema', 'toArray', 'fromArray']),
    f'{AI_NS}Tools\\DTO\\WebSearch': ('Tools/DTO/WebSearch.php', ['__construct', 'getAllowedDomains', 'getDisallowedDomains', 'getJsonSchema', 'toArray', 'fromArray']),
    f'{AI_NS}Files\\ValueObjects\\MimeType': ('Files/ValueObjects/MimeType.php', [
        '__construct', 'isValid', 'fromExtension', 'toExtension', 'isType',
        'isImage', 'isAudio', 'isVideo', 'isText', 'isDocument', 'equals', '__toString',
    ]),
    f'{AI_NS}Files\\DTO\\File': ('Files/DTO/File.php', [
        '__construct', 'detectAndProcessFile', 'isUrl', 'convertFileToBase64',
        'getFileType', 'isInline', 'isRemote', 'getUrl', 'getBase64Data',
        'getDataUri', 'getMimeType', 'getMimeTypeObject', 'isVideo', 'isImage',
        'isAudio', 'isText', 'isDocument', 'isMimeType', 'determineMimeType',
        'getJsonSchema', 'toArray', 'fromArray', '__clone',
    ]),
    f'{AI_NS}Providers\\Models\\DTO\\ModelConfig': ('Providers/Models/DTO/ModelConfig.php', [
        'setOutputModalities', 'getOutputModalities',
        'setSystemInstruction', 'getSystemInstruction',
        'setCandidateCount', 'getCandidateCount',
        'setMaxTokens', 'getMaxTokens',
        'setTemperature', 'getTemperature',
        'setTopP', 'getTopP',
        'setTopK', 'getTopK',
        'setStopSequences', 'getStopSequences',
        'setPresencePenalty', 'getPresencePenalty',
        'setFrequencyPenalty', 'getFrequencyPenalty',
        'setLogprobs', 'getLogprobs',
        'setTopLogprobs', 'getTopLogprobs',
        'setFunctionDeclarations', 'getFunctionDeclarations',
        'setWebSearch', 'getWebSearch',
        'setOutputFileType', 'getOutputFileType',
        'setOutputMimeType', 'getOutputMimeType',
        'setOutputSchema', 'getOutputSchema',
        'validateMediaOrientationAspectRatioCompatibility',
        'setOutputMediaOrientation', 'getOutputMediaOrientation',
        'setOutputMediaAspectRatio', 'getOutputMediaAspectRatio',
        'setOutputSpeechVoice', 'getOutputSpeechVoice',
        'setCustomOption', 'setCustomOptions', 'getCustomOptions',
        'getJsonSchema', 'toArray', 'fromArray', '__clone',
    ]),
}
for _cls, (_path, _methods) in AI_EXTRA_METHODS.items():
    for _m in _methods:
        COUNTS[f'{_cls}::{_m}'] = 128
        SOURCES[f'{_cls}::{_m}'] = f'wp-includes/php-ai-client/src/{_path}'
import ai_http_corpus
for _cls, _m in ai_http_corpus.all_methods():
    COUNTS[f'{_cls}::{_m}'] = 128
    SOURCES[f'{_cls}::{_m}'] = ai_http_corpus.source(_cls)
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}

KEYS = ['0', '1', '-1', '-0', '12', '12\n', '\n12', ' 1', '1 ', '1.5', 'a', '', '-', '--1', '+1', '1e3', '0x1', '٣', '99999999999999999999']


REFERENCES = ['example.com', '*.example.com', '*.com', '*', '*.', 'a.*.com', 'a*.example.com', '*a.example.com', 'www.example.com', 'EXAMPLE.com',
              'example.com.', '.example.com', 'a..b', '', '0', 'a.0.b', '0.a.b', 'a b.com', 'a\tb.com', 'a\nb.com', 'a\x0bb.com', 'a\x0cb.com',
              '*.*.com', '*.a.com', '*.a.b.com', 'xn--bcher-kva.example', 'bücher.example', '127.0.0.1', '*.0.0.1', '1.2.3.4', 'a.b.c.d.e', 'localhost',
              '*.localhost', 'a-b.example.com', '0.0', '*.0', '*.0.com', 'a.', 'a.b.', '\n', ' ']
HOSTS = ['example.com', 'www.example.com', 'WWW.example.com', 'a.b.example.com', 'com', '127.0.0.1', '1.2.3.4', '4.3.2.1', '1.2.3.04', '1.2.3', '1.2.3.4.5',
         '999.1.1.1', 'localhost', '', 'example.com.', '.example.com', 'bücher.example', 'xn--bcher-kva.example', '*.example.com', 'a.0.b', '0']


def cert(altnames=None, cn=None, odd=None):
    ext = [('subjectAltName', altnames)] if altnames is not None else []
    subject = [('CN', cn)] if cn is not None else []
    pairs = []
    if ext or odd == 'empty-ext':
        pairs.append(('extensions', arr(ext)))
    if subject or odd == 'empty-subject':
        pairs.append(('subject', arr(subject)))
    return arr(pairs)


ALTNAMES = ['DNS:example.com', 'DNS:*.example.com', 'DNS: www.example.com ', 'DNS:example.com, DNS:www.example.com', 'IP Address:1.2.3.4',
            'IP Address:1.2.3.4, DNS:a.example.com', 'dns:example.com', 'DNS:', 'DNS:*', 'DNS:*.com', ' DNS:example.com', 'DNS:a.b.example.com',
            'email:x@y, DNS:*.example.com', '', '0', 'URI:http://x', 'DNS:example.com,DNS:*.b.com', 'DNS:  ,DNS:example.com']
CNS = ['example.com', '*.example.com', 'www.example.com', '', '0', '*', 'a.b.example.com', 'EXAMPLE.COM', '*.com', '1.2.3.4']
PORT_TYPES = ['http', 'HTTPS', 'acap', 'Dict', 'ftp', '', 'class', 'CLASS', 'http ', ' http', 'https\n', '80', 'self::HTTP', 'Http', 'dict', 'ACAP']


OFFSETS = ['Content-Type', 'content-type', 'CONTENT-TYPE', 'X-A', 'x-a', 'Set-Cookie', 'set-cookie', 'ÄB', 'äb', '', '5', '05', 5, 0, -1, '-1', None, ' a', 'a ']
VALUES = [hx('text/html'), hx('a'), hx(''), hx('0'), 1, 0, None, True, False, hx('b, c'), seq([hx('a'), hx('b')]), seq([]), seq([1, None, True, False])]
DATA_POOL = [arr([]), arr([('Content-Type', 'text/html'), ('X-A', 'a')]), arr([('A', 'x'), ('a', 'y'), ('B', 'z')]), arr([(5, 'five'), ('6', 'six')]),
             arr([('K', None), ('L', 0)]), arr([('M', seq([hx('p'), hx('q')]))]), arr([('', 'empty')]), arr([(0, 'zero'), (1, True)])]
BAD_DATA = [None, True, 5, 1.5, hx('str'), obj('plain')]


def off(rng):
    o = rng.choice(OFFSETS)
    return hx(o) if isinstance(o, str) else o


def dict_program(rng, function, headers):
    focus = function.split('::')[1]
    data = rng.choice(BAD_DATA) if (focus == '__construct' and rng.random() < .25) else rng.choice(DATA_POOL)
    ops = []
    kinds = ['set', 'get', 'exists', 'unset', 'getall', 'iter'] + (['values', 'flatten'] if headers else [])
    focus_op = {'offsetExists': 'exists', 'offsetGet': 'get', 'offsetSet': 'set', 'offsetUnset': 'unset', 'getIterator': 'iter',
                'getAll': 'getall', 'getValues': 'values', 'flatten': 'flatten', '__construct': 'getall'}[focus]
    for _ in range(rng.randint(2, 7)):
        kind = rng.choice(kinds)
        if kind == 'set':
            ops.append(['set', off(rng) if rng.random() < .92 else None, rng.choice(VALUES)])
        elif kind in ('get', 'exists', 'unset'):
            ops.append([kind, off(rng)])
        elif kind == 'values':
            ops.append(['values', off(rng) if rng.random() < .85 else rng.choice([True, 1.5, seq([])])])
        elif kind == 'flatten':
            ops.append(['flatten', rng.choice(VALUES)])
        else:
            ops.append([kind])
    at = rng.randint(0, len(ops))
    if focus_op == 'set':
        ops.insert(at, ['set', off(rng), rng.choice(VALUES)])
    elif focus_op in ('get', 'exists', 'unset'):
        ops.insert(at, [focus_op, off(rng)])
    elif focus_op == 'values':
        ops.insert(at, ['values', off(rng)])
    elif focus_op == 'flatten':
        ops.insert(at, ['flatten', rng.choice(VALUES)])
    else:
        ops.insert(at, [focus_op])
    return {'headers': headers, 'data': data, 'ops': ops}


# The PHP class caches parses by their argument alone (set_iri, set_authority, set_path), so an authority whose
# result depends on the scheme (default ports, file://localhost) only appears under that scheme: the goldens then do
# not depend on which cases ran before.
SCHEMES = ['http', 'https', 'HTTP', 'ftp', 'foo', 'mailto', 'urn', 'a+b-c.d', 'file', '', None]
PLAIN_AUTHORITIES = ['example.com', 'Example.COM', 'user:pw@example.com', 'user@example.com:8080', 'example.com:8080', '[::1]', '[2001:DB8::1]',
                     '[fe80:0:0:0:0:0:0:1]', 'ex%41mple.com', 'bücher.example', 'a b.com', '', 'u@', '@h', 'a@b@c.com', 'h:',
                     'h:99999999999999999999', 'h:0', 'h:00', '%zz.com', 'ex%2Fample.com', 'USER:Pw@HOST']
# An authority that fails to parse leaves scheme-normalisation side effects the PHP cache then skips; every use of one is unique.
FAILING = ['[bad{n}]', '[::1{n}', 'h:x{n}', ':80x{n}', 'h:1:{n}', '[{n}]', 'h:{n}z']
_UNIQUE = [0]


def unique(rng, pool):
    _UNIQUE[0] += 1
    return rng.choice(pool).format(n=_UNIQUE[0])


def fresh_authority(rng):
    _UNIQUE[0] += 1
    n = _UNIQUE[0]
    return rng.choice(['host{n}.example', 'USER{n}:Pw@Host{n}.EXAMPLE', 'h{n}.example:8{n}', '[::{n}]', 'ex%41{n}.com', 'bü{n}.example', 'a b{n}.com', 'u{n}@', '{n}.example:']).format(n=n)
SCHEME_AUTHORITIES = {'http': ['example.com:80', 'user@example.com:80'], 'https': ['example.com:443'], 'file': ['localhost', 'LOCALHOST'], 'acap': ['example.com:674'],
                      'dict': ['example.com:2628']}
PATHS = ['', '/', '/a/b/../c/./d', 'a/b', '../x', './y', '/a/%7Efoo', '/a%2fb', '/ü/ö', '/a b', '/a%zz', '/%e4%bd%a0', 'a:b/c', '/a/./b/.', '/a/..', '/../a',
         '/a%41b', '/~tilde', '/%7e', '/a;b=c', '/\x01ctl', '/a\x7fb', '/%c3%bc', '/%c3', '/%c0%af', '/\xc3\xbc', '/\xff\xfe', '/a?b', '/a/b/', 'x']
QUERIES = [None, '', 'a=b', 'a=ü', 'x y', '%41', '?', 'a=b&c=d', '%zz', '\ue000', '😀', 'a#b']
FRAGMENTS = [None, '', 'frag', 'ü', 'a b', '%41', '#', 'a/b?c']


def random_iri(rng, allow_failing=True):
    scheme = rng.choice(SCHEMES)
    if scheme in ('http', 'https', 'file') and rng.random() < .5:
        auth = rng.choice(SCHEME_AUTHORITIES[scheme] + PLAIN_AUTHORITIES)
    elif allow_failing and rng.random() < .15:
        auth = unique(rng, FAILING)
    else:
        auth = rng.choice(PLAIN_AUTHORITIES) if rng.random() < .7 else None
    if scheme == 'HTTP':
        auth = rng.choice(PLAIN_AUTHORITIES) if auth in SCHEME_AUTHORITIES['http'] else auth
    iri = ''
    if scheme:
        iri += scheme + ':'
    if auth is not None:
        iri += '//' + auth
    path = rng.choice(PATHS)
    if auth is not None and path and not path.startswith('/'):
        path = '/' + path
    iri += path
    q = rng.choice(QUERIES)
    if q is not None:
        iri += '?' + q
    f = rng.choice(FRAGMENTS)
    if f is not None:
        iri += '#' + f
    return iri


def random_iri_good(rng):
    while True:
        iri = random_iri(rng, False)
        if '\n' not in iri and 'h:' not in iri:
            return iri


RAW_IRIS = ['http://example.com/a/b?c#d', 'HTTP://EXAMPLE.com:80/%7Euser/', 'https://example.com:443', 'file:///etc/hosts', 'file://localhost/x', 'urn:isbn:0451450523',
            'mailto:a@b.c', '//example.com/path', '/just/a/path', 'relative/path', '?query', '#frag', '', 'a:b', '1a:b', 'http://[::1]:8080/', 'http://[::1', 'a b',
            ' http://trim.example/ ', 'http://example.com/a\nb', 'http://example.com/#a\nb', '../up', 'g:h', 'http://a/b/c/d;p?q', 'x:/y/../z', ':foo', 'http://ü.example/ü?ü#ü',
            'http://example.com:abc/', 'http://user:pw@host:99/p', 'dict://example.com:2628/d:word', 'acap://example.com:674/', 'foo://a/%41%7e%5f/']
BASE_IRIS = ['http://a/b/c/d;p?q', 'http://example.com', 'http://example.com/', 'http://example.com/a/b/', 'https://u@h:8443/x?y#z', 'file:///a/b', 'mailto:x@y', '/rel',
             '', 'foo:bar', 'http://a/b/c/d', 'urn:a:b', 'http://[::1]/p']
REL_IRIS = ['g', './g', 'g/', '/g', '//g', '?y', 'g?y', '#s', 'g#s', 'g?y#s', ';x', 'g;x', '', '.', './', '..', '../', '../g', '../..', '../../g', '../../../g', '/./g', '/../g',
            'g.', '.g', 'g..', '..g', './../g', './g/.', 'g/./h', 'g/../h', 'g;x=1/./y', 'g;x=1/../y', 'http:g', 'http://other/p', 'ftp:x', 'a:b', 'u@h', '//u@h:80/x', '%41', 'ü']
# IRIs that parse fully (a failing scheme or authority stops set_iri halfway, which the PHP cache then reproduces
# from other objects' leftovers).
GOOD_IRIS = [i for i in RAW_IRIS if i not in ('http://[::1', 'http://example.com:abc/', '1a:b', 'http://example.com/#a\nb')]
IRI_ARGS = ['x', 'y']
SET_NAMES = ['iri', 'scheme', 'authority', 'iauthority', 'userinfo', 'iuserinfo', 'host', 'ihost', 'port', 'path', 'ipath', 'query', 'iquery', 'fragment', 'ifragment',
             'uri', 'Scheme', 'HOST', 'normalization', 'bogus', 'port', 'path']
UNSET_NAMES = [n for n in SET_NAMES[:15] if 'authority' not in n]
GET_NAMES = ['iri', 'uri', 'authority', 'iauthority', 'scheme', 'userinfo', 'iuserinfo', 'host', 'ihost', 'port', 'path', 'ipath', 'query', 'iquery', 'fragment',
             'ifragment', 'normalization', 'bogus', 'xport', 'ischeme', 'i', '', 'IRI', 'Scheme', 'ihos']
ISSET_NAMES = GET_NAMES + ['get_iri', 'GET_URI', 'set_iri', 'is_valid']


def iri_value(rng, kind='any'):
    v = rng.random()
    if v < .05:
        return None
    if v < .1:
        return rng.choice([5, True, 1.5, seq([]), obj('plain')])
    if v < .13:
        return obj('stringable')
    return hx(rng.choice(RAW_IRIS) if v < .6 else random_iri(rng))


def set_value(rng, name):
    v = rng.random()
    if name in ('port',) and v < .5:
        return rng.choice([hx('80'), hx('8080'), 8080, hx(''), hx('x'), hx('0'), hx('99999999999999999999'), None, 443, hx('0443'), hx(' 1')])
    if v < .08:
        return None
    if v < .12:
        return rng.choice([5, 0])
    pool = {'scheme': ['http', 'HTTPS', 'ftp', 'a+b', '1a', '', 'a b', 'x\n', 'a:'], 'host': PLAIN_AUTHORITIES[:12] + ['', '[::1]', '[bad]', 'EX%41.com', 'Ünï.com'],
            'path': PATHS, 'query': [q for q in QUERIES if q is not None], 'fragment': [f for f in FRAGMENTS if f is not None],
            'userinfo': ['u', 'u:p', 'ü', '', 'a b', '%41', '@'], 'authority': None, 'iri': GOOD_IRIS}
    base = name.lstrip('i') if name.startswith('i') and name not in ('iri',) else name
    base = {'iauthority': 'authority'}.get(name, base).lower()
    if base == 'authority':
        return hx(fresh_authority(rng))
    return hx(rng.choice(pool.get(base, GOOD_IRIS)))


def iri_program(rng, function):
    focus = function.split('::')[1]
    ctor = iri_value(rng)
    ops = []
    for _ in range(rng.randint(1, 4)):
        kind = rng.choice(['get', 'get', 'set', 'isset', 'unset', 'tostring', 'valid', 'absolutize'])
        if kind == 'get':
            ops.append(['get', hx(rng.choice(GET_NAMES))])
        elif kind == 'set':
            name = rng.choice(SET_NAMES)
            ops.append(['set', hx(name), set_value(rng, name)])
        elif kind == 'isset':
            ops.append(['isset', hx(rng.choice(ISSET_NAMES))])
        elif kind == 'unset':
            ops.append(['unset', hx(rng.choice(UNSET_NAMES))])
        elif kind == 'absolutize':
            ops.append(['absolutize', rng.choice([hx(rng.choice(BASE_IRIS)), {'iri': rng.choice(BASE_IRIS)}]), rng.choice([hx(rng.choice(REL_IRIS)), {'iri': rng.choice(REL_IRIS)}])])
        else:
            ops.append([kind])
    calls = {
        '__toString': lambda: ['tostring'],
        '__get': lambda: ['get', hx(rng.choice(GET_NAMES))],
        '__isset': lambda: ['isset', hx(rng.choice(ISSET_NAMES))],
        '__set': lambda: (lambda n: ['set', hx(n), set_value(rng, n)])(rng.choice(SET_NAMES)),
        '__unset': lambda: ['unset', hx(rng.choice(UNSET_NAMES))],
        '__wakeup': lambda: ['wakeup'],
        'absolutize': lambda: ['absolutize', rng.choice([hx(rng.choice(BASE_IRIS)), {'iri': rng.choice(BASE_IRIS)}]), rng.choice([hx(rng.choice(REL_IRIS)), {'iri': rng.choice(REL_IRIS)}])],
        'get_authority': lambda: ['call', 'get_authority'], 'get_iauthority': lambda: ['call', 'get_iauthority'],
        'get_iri': lambda: ['call', 'get_iri'], 'get_uri': lambda: ['call', 'get_uri'], 'is_valid': lambda: ['valid'],
        'parse_iri': lambda: ['call', 'parse_iri', hx(rng.choice(RAW_IRIS) if rng.random() < .5 else random_iri(rng))],
        'remove_dot_segments': lambda: ['call', 'remove_dot_segments', hx(rng.choice(PATHS + ['/a/b/c/./../../g', 'mid/content=5/../6', '/./', '/.', '/..', '.', '..', './', '../', 'a/..', '/a/b/..', '/a/./b/../../c']))],
        'remove_iunreserved_percent_encoded': lambda: ['pct', hx(''.join(rng.choice(['%41', '%7e', '%7E', '%5f', '%2F', '%2d', '%2D', '%c3%bc', '%C3%BC', '%c3', '%e4%bd%a0', '%c0%af', '%ff', '%80', '%f0%9f%98%80', '%ef%bf%be', '%ed%a0%80', '%30', '%39', '%3a', '%7f', '%a0', '%e2%80%80', '%ee%80%80', '%ef%b7%90', '%f4%8f%bf%bd']) for _ in range(rng.randint(1, 4))))],
        'replace_invalid_with_pct_encoding': lambda: ['call', 'replace_invalid_with_pct_encoding', hx(rng.choice(PATHS + QUERIES[1:] + FRAGMENTS[1:] + ['%41%zz', '%', '%%', 'a%4', '%e4%bd%a0x', '\ue000x', '\U0010FFFD', '\xf4\x8f\xbf\xbf', '\xed\xa0\x80', '\xc0\xaf'])), hx(rng.choice(['!$&\'()*+,;=@:/', '!$&\'()*+,;=:@/?', '!$&\'()*+,;=', ''])), rng.choice([True, False])],
        'scheme_normalization': lambda: ['call', 'scheme_normalization'],
        'set_authority': lambda: ['call', 'set_authority', rng.choice([None, hx(fresh_authority(rng)), hx(unique(rng, FAILING))])],
        'set_fragment': lambda: ['call', 'set_fragment', rng.choice([None, hx(rng.choice(FRAGMENTS[1:]))])],
        'set_host': lambda: ['call', 'set_host', rng.choice([None, hx(rng.choice(PLAIN_AUTHORITIES[:12] + ['EX%41.com', '[::1]', '[bad]', '[]', '[', ']']))])],
        'set_iri': lambda: ['call', 'set_iri', rng.choice([None, hx(rng.choice(GOOD_IRIS)), hx(random_iri_good(rng))])],
        'set_path': lambda: ['call', 'set_path', rng.choice([None, hx(rng.choice(PATHS))])],
        'set_port': lambda: ['call', 'set_port', rng.choice([None, hx('80'), hx('x'), hx(''), hx('0'), hx('443'), hx('8080'), hx('99999999999999999999'), 22])],
        'set_query': lambda: ['call', 'set_query', rng.choice([None, hx(rng.choice(QUERIES[1:]))])],
        'set_scheme': lambda: ['call', 'set_scheme', rng.choice([None, hx('http'), hx('HTTPS'), hx('1a'), hx(''), hx('a+b'), hx('x\n')])],
        'set_userinfo': lambda: ['call', 'set_userinfo', rng.choice([None, hx(rng.choice(['u', 'u:p', 'ü', '', 'a b', '%41', '@', '%zz']))])],
        'to_uri': lambda: ['call', 'to_uri', rng.choice([hx(rng.choice(RAW_IRIS)), hx('ü/%41'), None, 5, hx('')])],
    }
    if focus in calls:
        ops.insert(rng.randint(0, len(ops)), calls[focus]())
    # Setters that run scheme normalisation depend on the object's path: keep the authority setters off empty paths.
    return {'ctor': ctor, 'ops': ops, 'dump': True}


UTF8 = ['bücher', 'bücher.example', '日本語', '日本語.jp', '😀', 'ü', 'üüüüüüüüüüüüüüüüüüüüüüüüüüüüüüüü', 'ünïcödé-ünïcödé-ünïcödé-ünïcödé-ünïcödé-ünïcödé-xx',
        'ünïcödé-ünïcödé-ünïcödé-ünïcödé-ünïcödé-ünïcödé-xxxxxxxxxxxxxxxx', 'xn--bcher-kva', 'xn--ü', 'mañana', 'a\xc3', '\xff', '\xc0\xaf', '\xef\xbf\xbe',
        '\xed\xa0\x80', '\xf8\x88\x80\x80\x80', '\xc2\x80', '\xc2\x9f', '\xc2\xa0', '\xe0\x80\x80', 'a\x01ü', '\x7fü', '\xee\x80\x80', '\xef\xb7\x90',
        '\xf4\x8f\xbf\xbd', '\xf0\x9f\x98', 'ü\xc3\x28', 'abc-ü-def', 'ABC-Ü', '-ü', 'ü-', 'a.b', 'ü.ü', '', '.', '..', 'a..b', 'x' * 63, 'x' * 64, 'x' * 70,
        'ü' + 'x' * 55, 'ü' + 'x' * 56, 'ü' * 31, 'ü' * 32, 'ᾳ', 'ǅ', 'ß', 'İ', 'ﬁ', '\u200b', '\u2028', 'a\u0300', '\ud7ff', '\uf8ff', '\uf900', '\U000effff', '\U000f0000']


HOOK_NAMES = ['a', 'b', 'curl.before_send', 'fsockopen.after_headers', 'fsockopen.remote_socket', 'fsockopen.remote_host_path', '5', '', 'x y']
PRIORITIES = [0, 1, -1, 10, 5, 100, hx('3'), hx('-2'), hx('x'), hx(''), None, 1.5, True, hx('7'), 0, 0]
CALLBACKS = [{'cb': hx('a')}, {'cb': hx('b')}, {'cb': hx('c')}, hx('wprs_rq_cb_fn'), hx('no_such_function'), hx(''), 5, None, True, seq([]), hx('Wprs_Rq_Cb::nope'), {'cb': hx('a')}, {'cb': hx('d')}]
PARAMS = [seq([]), seq([hx('x')]), seq([1, None, hx('y')]), arr([('k', 'v'), ('z', 2)]), None, hx('str'), 5, seq([seq([1])])]
BASIC_CTORS = [None, None, seq([hx('user'), hx('pass')]), seq([hx('u'), None]), seq([5, True]), arr([('a', 'u'), ('b', 'p')]), seq([]), seq([1, 2, 3]), hx('str'), 5, True, 1.5,
               obj('plain'), seq([seq([1]), hx('p')]), seq([hx(''), hx('')]), arr([(0, 'only-zero'), ('x', 'y')])]
PROXY_CTORS = [None, hx('http://proxy:8080'), hx(''), seq([hx('p:1')]), seq([hx('p:1'), hx('u'), hx('pw')]), seq([]), seq([1, 2]), seq([1, 2, 3, 4]), 5, True, 1.5, obj('plain'),
               arr([('x', 'y')]), arr([('a', 1), ('b', 2), ('c', 3)]), seq([None]), seq([hx('p'), None, None]), seq([hx('p'), 0, 0])]


def obj_program(rng, function):
    cls = function.split('::')[0].rsplit('\\', 1)[1]
    kind = {'Hooks': 'hooks', 'Basic': 'basic', 'Http': 'proxy'}[cls]
    method = function.split('::')[1]
    ctor = {'hooks': None, 'basic': None, 'proxy': None}[kind]
    if kind == 'basic':
        ctor = rng.choice(BASIC_CTORS)
    if kind == 'proxy':
        ctor = rng.choice(PROXY_CTORS)

    # Hooks that attach() registers methods on are never dispatched: curl_setopt() on a non-handle throws.
    names = HOOK_NAMES if kind == 'hooks' else [n for n in HOOK_NAMES if '.' not in n]

    def reg():
        return ['register', hx(rng.choice(names)), rng.choice(CALLBACKS), rng.choice(PRIORITIES)]

    def disp():
        return ['dispatch', hx(rng.choice(names)), rng.choice(PARAMS)]

    ops = []
    for _ in range(rng.randint(0, 6)):
        k = rng.random()
        if k < .4:
            ops.append(reg())
        elif k < .7:
            ops.append(disp())
        elif kind != 'hooks' and k < .8:
            ops.append(['attach'])
        else:
            ops.append(reg())
    focus = {'register': reg, 'dispatch': disp, '__wakeup': lambda: ['wakeup'], 'fsockopen_header': lambda: ['header', hx(rng.choice(['', 'GET / HTTP/1.1\r\n', 'x']))],
             'getAuthString': lambda: ['auth'], 'get_auth_string': lambda: ['auth'], 'fsockopen_remote_socket': lambda: ['socket', hx(rng.choice(['', 'tcp://x:80']))],
             'fsockopen_remote_host_path': lambda: ['hostpath', hx(rng.choice(['/a', ''])), hx(rng.choice(['http://x/y', '']))], '__construct': lambda: ['auth'] if kind != 'hooks' else disp(),
             }
    if method == 'register' and kind != 'hooks':
        ops.insert(rng.randint(0, len(ops)), ['attach'])
    else:
        ops.insert(rng.randint(0, len(ops)), focus[method]())
    if method == 'dispatch':
        # make sure something is registered first on some programs
        ops.insert(0, ['register', hx(rng.choice(names)), rng.choice(CALLBACKS[:3]), rng.choice(PRIORITIES[:6])])
        ops.insert(1, ['register', hx(rng.choice(names)), rng.choice(CALLBACKS[:3]), rng.choice(PRIORITIES[:6])])
    return {'kind': kind, 'ctor': ctor, 'ops': ops}


STATUS_CODES = [304, 305, 306, 400, 401, 402, 403, 404, 405, 406, 407, 408, 409, 410, 411, 412, 413, 414, 415, 416, 417, 418, 428, 429, 431, 500, 501, 502, 503, 504, 505, 511]
CODE_VALUES = [200, 201, 204, 300, 301, 302, 303, 304, 305, 306, 307, 308, 310, 399, 400, 404, 418, 499, 500, 503, 511, 599, 0, 1, -404, 99999999999, 404.7, 307.5, 399.9, 400.0, hx('404'), hx('301'), hx('307'),
               hx('308'), hx(''), hx('0'), hx(' 404'), hx('404abc'), hx('x'), False, None, True]
REASONS = [None, None, hx('Custom'), hx(''), hx('Not Found!'), 5, hx('0')]


def response_value(rng):
    return rng.choice([{'response': rng.choice([200, 404, 500, 0, hx('403')])}, None, hx('data'), 5, seq([hx('d')])])


def misc_program(rng, function):
    if function in PCLZIP_FUNCS and '::' not in function:
        return [pclzip_program(rng, function) for _ in range(COUNTS[function])]
    cls, method = function.rsplit('::', 1)
    cls = cls.split('\\', 2)[2]
    if cls == 'Exception':
        args = [hx(rng.choice(['msg', '', 'Ünï', '404 x'])), rng.choice([hx('type.a'), hx(''), None, 5]), rng.choice([None, hx('d'), seq([1]), {'response': 404}, 5]), rng.choice([0, 1, -1, 404, 0, 99999])]
        return {'exc': {'kind': 'exception', 'args': args[:rng.choice([2, 3, 4])]}}
    if cls == 'Exception\\Http':
        if method == 'get_class':
            return {'get_class': rng.choice(CODE_VALUES + STATUS_CODES + STATUS_CODES)}
        kind = rng.choice(['Http', 'Http'] + [f'Status{c}' for c in STATUS_CODES])
        return {'exc': {'kind': kind, 'args': [rng.choice(REASONS), response_value(rng)][:rng.choice([0, 1, 2])]}}
    if cls == 'Exception\\Http\\StatusUnknown':
        return {'exc': {'kind': 'StatusUnknown', 'args': [rng.choice(REASONS), response_value(rng)][:rng.choice([0, 1, 2])]}}
    if cls == 'Exception\\Transport\\Curl':
        args = [rng.choice([hx('cURL error'), None, hx(''), 5]), rng.choice([hx('cURLEasy'), hx('cURLMulti'), None, hx('x')]), rng.choice([None, hx('d'), {'response': 1}]), rng.choice([0, 28, 6, None, -1, 7])]
        return {'exc': {'kind': 'curl', 'args': args[:rng.choice([2, 3, 4])]}}
    if cls == 'Exception\\InvalidArgument':
        return {'create': 'ia', 'args': [rng.choice([1, 2, 3]), hx(rng.choice(['$a', '$hook', '$x'])), hx(rng.choice(['string', 'string|Stringable', 'array|ArrayAccess'])), rng.choice([None, True, 5, 1.5, hx('s'), seq([]), obj('plain')])]}
    if cls == 'Exception\\ArgumentCount':
        return {'create': 'ac', 'args': [hx(rng.choice(['an array with exactly two elements', 'one or three'])), rng.choice([0, 1, 3, 10]), hx(rng.choice(['authbasicbadargs', 'x']))]}
    # Response
    props = {}
    if rng.random() < .9:
        props['status_code'] = rng.choice(CODE_VALUES)
    if rng.random() < .7:
        props['success'] = rng.choice([True, False, None, 1, 0, hx(''), hx('0')])
    if rng.random() < .8:
        props['body'] = hx(rng.choice(['{"a":1}', '[1,2,{"b":[true,null]}]', '', 'not json', '{"a":', '"str"', '12', '{"a":{"b":{"c":1}}}', '[[1]]', '\xff', '{"a":1}x', ' [] ', 'null', '"\\ud800"', '1e400', '{"":1}', '{"0":1,"1":2}']))
    ops = []
    for _ in range(rng.randint(1, 4)):
        k = rng.choice(['is_redirect', 'throw', 'throw', 'decode', 'decode', 'construct'])
        if k == 'throw':
            ops.append(['throw'] + rng.choice([[], [True], [False], [None], [0], [hx('1')]]))
        elif k == 'decode':
            ops.append(['decode', True, rng.choice([512, 1, 2, 3, 0, -1, 512])])
        else:
            ops.append([k])
    ops.insert(rng.randint(0, len(ops)), {'__construct': ['construct'], 'is_redirect': ['is_redirect'], 'throw_for_status': ['throw'], 'decode_body': ['decode', True, 512]}[method])
    return {'response': props, 'ops': ops}


import datetime as _dt
REF = 1_700_000_000
_DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
_FULL = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
_MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']


def date_string(rng):
    when = _dt.datetime(1999, 1, 1) + _dt.timedelta(seconds=rng.randrange(0, 60 * 60 * 24 * 365 * 30))
    fmt = rng.choice(['rfc1123', 'rfc850', 'asctime', 'garbage', 'garbage2', 'empty'])
    d = when.weekday()
    if fmt == 'rfc1123':
        return f'{_DAYS[d]}, {when.day:02d} {_MON[when.month - 1]} {when.year} {when:%H:%M:%S} GMT'
    if fmt == 'rfc850':
        return f'{_FULL[d]}, {when.day:02d}-{_MON[when.month - 1]}-{when.year % 100:02d} {when:%H:%M:%S} GMT'
    if fmt == 'asctime':
        return f'{_DAYS[d]} {_MON[when.month - 1]} {when.day:2d} {when:%H:%M:%S} {when.year}'.replace('  ', ' ')
    return {'garbage': 'garbage', 'garbage2': 'not-a-date', 'empty': ''}[fmt]


ATTR_NAMES = ['Expires', 'expires', 'Max-Age', 'max-age', 'Domain', 'domain', 'Path', 'path', 'Secure', 'HttpOnly', 'SameSite', 'x-custom', 5]
DOMAINS = ['example.com', '.example.com', 'Example.COM', 'sub.example.com', '', '0', '.', 'com', '1.2.3.4', '.1.2.3.4']
PATHS_C = ['/', '/a', '/a/', '/a/b', '', '/ab', 'a', '/a b']


def cookie_attributes(rng):
    pairs = []
    for _ in range(rng.randint(0, 5)):
        name = rng.choice(ATTR_NAMES)
        lname = name.lower() if isinstance(name, str) else ''
        if lname == 'expires':
            value = hx(date_string(rng)) if rng.random() < .85 else rng.choice([REF + 100, REF - 100, 0])
        elif lname == 'max-age':
            value = rng.choice([hx('3600'), hx('0'), hx('-5'), hx('abc'), hx(''), 60, -1, 0, hx('99999999999'), hx('1.5'), hx(' 5'), hx('12\n')])
        elif lname == 'domain':
            value = hx(rng.choice(DOMAINS))
        elif lname == 'path':
            value = hx(rng.choice(PATHS_C))
        elif lname in ('secure', 'httponly'):
            value = rng.choice([True, hx(''), hx('1'), None])
        else:
            value = rng.choice([hx('v'), True, 5, None, hx('')])
        pairs.append((name, value))
    return pairs


def cookie_args(rng):
    pairs = cookie_attributes(rng)
    attrs = rng.choice([arr(pairs), {'dict': arr(pairs)}, {'dict': arr(pairs)}])
    flags = rng.choice([arr([]), arr([('host-only', False)]), arr([('persistent', True), ('host-only', False)]), arr([('x', 1)]), arr([(0, 'a')])])
    return [hx(rng.choice(['sid', '', 'a b', 'ü'])), hx(rng.choice(['abc', '', 'v=1', ' x '])), attrs, flags, REF]


def normalize_attribute_op(rng):
    name = rng.choice(['expires', 'Expires', 'MAX-AGE', 'max-age', 'domain', 'Path', 'x'])
    if name.lower() == 'expires':
        # strtotime() reads bare numbers as clock times or years: only dates and plain garbage.
        value = rng.choice([hx(date_string(rng)), hx(date_string(rng)), hx('garbage'), hx(''), 5, None, hx('abc')])
    else:
        value = rng.choice([hx(date_string(rng)), hx('3600'), hx('-1'), hx('abc'), 5, True, None, hx('.example.com'), hx(''), hx('0'), hx('12\n'), hx('1.5')])
    return ['normalize_attribute', hx(name), value]


def cookie_program(rng, function):
    method = function.split('::')[1]
    if method == 'parse':
        header = rng.choice(['sid=abc', 'sid=abc; Path=/; Domain=.example.com', 'a=b=c; Expires=' + date_string(rng) + '; Secure', 'justvalue; HttpOnly', '', ';', '=', 'k=; Max-Age=60',
                             'k=v; max-age=-1; MAX-AGE=5', 'k=v; Domain=; Path', 'k=v;;;Path=/x', ' k = v ; Path = /a ; domain = Ex.COM ', 'k=v; Expires=garbage', 'k=v; Max-Age', 'k=v; Domain=.',
                             'k=v; 5=x', 'k=v; a=b; A=c', 'k=v; Path=/a=b'])
        name = rng.choice(['', '', '', 'forced', '0', ' '])
        args = [hx(header), hx(name), rng.choice([REF, REF, None if 'ax-age' not in header.lower() and 'Max-Age' not in header else REF])]
        if rng.random() < .1:
            args = [rng.choice(NON_STRINGS), hx(name), REF]
        elif rng.random() < .1:
            args = [hx(header), rng.choice(NON_STRINGS), REF]
        elif rng.random() < .08:
            args[2] = rng.choice(NON_STRINGS[1:] + [hx('5')])
        return {'parse': args, 'ops': [['header'], ['set_cookie']]}
    if method == 'parse_from_headers':
        sets = ['sid=1; Path=/; Domain=example.com', 'a=b', 'a=b; Domain=.example.com; Path=/x', 'k=v; Domain=other.test', 'k=v; Path=relative', 'k=v; Domain=sub.example.com; Path=/p/q', 'x=y; Expires=' + date_string(rng),
                'sid=2', 'n=v; Domain=1.2.3.4', 'k=v; Domain=com']
        headers = [[hx('Set-Cookie'), hx(rng.choice(sets))] for _ in range(rng.randint(0, 4))]
        if rng.random() < .3:
            headers.append([hx(rng.choice(['set-cookie', 'SET-COOKIE'])), hx(rng.choice(sets))])
        if rng.random() < .1:
            headers.append([hx('Set-Cookie'), rng.choice([5, None, True])])
        if rng.random() < .2:
            headers.append([hx('X-Other'), hx('1')])
        origin = rng.choice([None, {'iri': 'http://example.com/'}, {'iri': 'https://sub.example.com/a/b/c'}, {'iri': 'http://other.test/p'}, {'iri': 'http://example.com'},
                             {'iri': 'file:///etc/x'}, {'iri': 'http://1.2.3.4/x'}, {'iri': 'http://www.example.com/a'}, hx('http://example.com/'), 5])
        return {'pfh': {'headers': headers, 'origin': origin, 'time': REF}, 'ops': []}
    args = cookie_args(rng)
    if method == '__construct' and rng.random() < .35:
        i = rng.randrange(5)
        args[i] = rng.choice(NON_STRINGS + [hx('s'), {'dict': arr([])}, obj('arrayaccess'), obj('traversable')])
    if method == '__construct' and rng.random() < .1:
        args[4] = None
        args[2] = arr([(n, v) for n, v in cookie_attributes(rng) if not (isinstance(n, str) and n.lower() == 'max-age')])
    ops = []
    for _ in range(rng.randint(1, 3)):
        ops.append(rng.choice([['str'], ['expired'], ['header'], ['set_cookie'], ['normalize'],
                               ['domain', hx(rng.choice(DOMAINS + ['www.example.com', 'a.b.example.com', 'other.test', 'x.1.2.3.4', 'example.com.']))],
                               ['path', hx(rng.choice(PATHS_C + ['/a/b/c', '/abc']))],
                               ['uri', {'iri': rng.choice(['http://example.com/a/b', 'https://sub.example.com/', 'http://other.test/a', 'http://example.com', 'file:///a', 'http://www.example.com/a/'])}]]))
    ops.insert(rng.randint(0, len(ops)), {
        '__construct': ['header'], '__toString': ['str'], 'is_expired': ['expired'], 'normalize': ['normalize'], 'format_for_header': ['header'], 'format_for_set_cookie': ['set_cookie'],
        'domain_matches': ['domain', rng.choice([hx(rng.choice(DOMAINS + ['www.example.com', 'a.b.example.com', 'other.test', 'x.1.2.3.4'])), 5, None, True])],
        'path_matches': ['path', rng.choice([hx(rng.choice(PATHS_C + ['/a/b/c'])), 5, None, 0, hx('0'), seq([hx('a')]), 1.5, True])],
        'uri_matches': ['uri', {'iri': rng.choice(['http://example.com/a/b', 'https://sub.example.com/', 'http://other.test/a', 'http://example.com', 'file:///a', 'http://www.example.com/a/'])}],
        'normalize_attribute': normalize_attribute_op(rng),
    }[method])
    return {'args': args, 'ops': ops}


def jar_cookie(rng):
    return {'cookie': {'name': hx(rng.choice(['sid', 'a', 'tok'])), 'value': hx(rng.choice(['1', 'x y', ''])), 'attrs': arr(cookie_attributes(rng)[:3]), 'ref': REF}}


def jar_entry(rng):
    r = rng.random()
    if r < .55:
        return jar_cookie(rng)
    if r < .85:
        return hx(rng.choice(['sid=abc', 'k=v; Domain=example.com; Path=/', 'plain', 'a=b; HttpOnly', 'x=y; Expires=' + date_string(rng)]))
    return rng.choice([5, None, True])


def jar_keys(rng):
    return rng.choice([hx('sid'), hx('a'), hx('tok'), hx('k'), 0, 1, hx(''), hx('5'), None, True, hx('x y')])


def jar_program(rng, function):
    method = function.split('::')[1]
    named = {}
    for _ in range(rng.randint(0, 3)):
        named[rng.choice(['sid', 'a', 'tok', 'k', 5])] = jar_entry(rng)
    entries = list(named.items())
    if rng.random() < .12:
        entries.append((0, jar_entry(rng)))
    jar = arr(entries)
    if method == '__construct' and rng.random() < .3:
        jar = rng.choice([None, True, 5, hx('str'), obj('plain'), seq([])])
    urls = ['http://example.com/', 'http://sub.example.com/a', 'https://other.test/', 'http://1.2.3.4/', hx('http://example.com/x'), 'file:///a', '']
    url = lambda: rng.choice([{'iri': u} if isinstance(u, str) else u for u in urls])
    hdrs = lambda: rng.choice([arr([]), arr([('X', 'y')]), arr([('Cookie', 'old')]), None])
    sets = ['sid=1; Path=/; Domain=example.com', 'a=b', 'k=v; Domain=.example.com; Path=/x', 'k=v; Domain=other.test', 'tok=9; Secure', 'sid=2; Domain=sub.example.com']
    redirect = lambda: ['redirect', rng.choice([{'iri': 'http://example.com/a/b'}, {'iri': 'https://sub.example.com/'}, hx('http://example.com/z'), {'iri': 'http://other.test/p'}]),
                        seq([seq([hx('Set-Cookie'), hx(rng.choice(sets))]) for _ in range(rng.randint(0, 3))])]
    ops = []
    for _ in range(rng.randint(1, 4)):
        k = rng.choice(['set', 'get', 'exists', 'unset', 'iter', 'normalize', 'register', 'before_request', 'redirect'])
        ops.append({'set': lambda: ['set', jar_keys(rng) if rng.random() < .93 else None, jar_entry(rng)], 'get': lambda: ['get', jar_keys(rng)], 'exists': lambda: ['exists', jar_keys(rng)],
                    'unset': lambda: ['unset', jar_keys(rng)], 'iter': lambda: ['iter'], 'normalize': lambda: ['normalize', jar_entry(rng), rng.choice([hx(''), hx('sid'), hx('k')])],
                    'register': lambda: ['register'], 'before_request': lambda: ['before_request', url(), hdrs()], 'redirect': redirect}[k]())
    ops.insert(rng.randint(0, len(ops)), {'__construct': lambda: ['iter'], 'normalize_cookie': lambda: ['normalize', jar_entry(rng), rng.choice([hx(''), hx('sid'), hx('k'), 5, None])],
                                          'offsetExists': lambda: ['exists', jar_keys(rng)], 'offsetGet': lambda: ['get', jar_keys(rng)], 'offsetSet': lambda: ['set', jar_keys(rng), jar_entry(rng)],
                                          'offsetUnset': lambda: ['unset', jar_keys(rng)], 'getIterator': lambda: ['iter'], 'register': lambda: ['register'],
                                          'before_request': lambda: ['before_request', url(), hdrs()], 'before_redirect_check': redirect}[method]())
    return {'jar': jar, 'ops': ops}


import gzip as _gzip
import zlib as _zlib

OPTION_NAMES = ['timeout', 'cookies', 'type', 'verify', 'x', 'auth', 'hooks', 5, '', 'Timeout']


def session_program(rng, function):
    method = function.split('::')[1]
    url = rng.choice([None, None, hx('http://example.com/base/'), hx('http://example.com'), hx('https://u@h:8443/a/b?q#f'), hx('/rel/'), hx(''), hx('mailto:x@y'), obj('stringable'), 5, True])
    headers = rng.choice([arr([]), arr([('X-A', 'a'), ('Accept', '*/*')]), arr([(0, 'zero')]), None, hx('s')])
    data = rng.choice([arr([]), arr([('a', 1), ('b', 2)]), arr([(0, 'x')]), seq([hx('p')]), None])
    options = rng.choice([arr([]), arr([('timeout', 5)]), arr([('cookies', seq([]))]), arr([('cookies', arr([('a', 'b')]))]), arr([('type', 'GET'), ('verify', False)]), arr([('x', None)]), None, hx('o')])
    if method != '__construct' and rng.random() < .9:
        headers = rng.choice([arr([]), arr([('X-A', 'a'), ('Accept', '*/*')]), arr([(0, 'zero')])])
        data = rng.choice([arr([]), arr([('a', 1), ('b', 2)]), arr([(0, 'x')])])
        options = rng.choice([arr([]), arr([('timeout', 5)]), arr([('cookies', seq([]))]), arr([('cookies', arr([('a', 'b')]))]), arr([('type', 'GET'), ('verify', False)]), arr([('x', None)])])
        if url in (5, True) or (isinstance(url, dict) and 'obj' in url and rng.random() < .5):
            url = hx('http://example.com/base/')
    name = lambda: (lambda n: hx(n) if isinstance(n, str) else n)(rng.choice(OPTION_NAMES))
    value = lambda: rng.choice([hx('v'), 5, None, True, seq([]), seq([hx('a')]), hx(''), hx('0')])

    def request():
        pairs = []
        if rng.random() < .9:
            pairs.append(('url', hx(rng.choice(['rel/path', '/abs', 'http://other.test/x', '?q=1', '#f', '', '../up', 'x:y']))) if rng.random() < .9 else ('url', None))
        if rng.random() < .85:
            pairs.append(('headers', rng.choice([arr([]), arr([('X-A', 'b'), ('X-B', 'c')]), arr([(0, 'one')]), None, hx('')])))
        if rng.random() < .85:
            pairs.append(('data', rng.choice([arr([]), arr([('a', 9), ('c', 3)]), arr([(0, 'y')]), None, hx('raw'), seq([hx('p')])])))
        if rng.random() < .85:
            pairs.append(('options', rng.choice([arr([]), arr([('timeout', 1), ('type', 'POST')]), arr([('x', 'y')])])))
        return arr(pairs)

    ops = []
    for _ in range(rng.randint(1, 4)):
        k = rng.choice(['get', 'set', 'isset', 'unset', 'merge'])
        ops.append({'get': lambda: ['get', name()], 'set': lambda: ['set', name(), value()], 'isset': lambda: ['isset', name()], 'unset': lambda: ['unset', name()],
                    'merge': lambda: ['merge', request(), rng.choice([True, False])]}[k]())
    ops.insert(rng.randint(0, len(ops)), {'__construct': lambda: ['get', hx('cookies')], '__get': lambda: ['get', name()], '__set': lambda: ['set', name(), value()],
                                          '__isset': lambda: ['isset', name()], '__unset': lambda: ['unset', name()], '__wakeup': lambda: ['wakeup'],
                                          'merge_request': lambda: ['merge', request(), rng.choice([True, False])]}[method]())
    return {'session': [url, headers, data, options], 'ops': ops}


def gz(data, **kw):
    return _gzip.compress(data, mtime=0, **kw)


def raw_deflate(data):
    c = _zlib.compressobj(9, _zlib.DEFLATED, -15)
    return c.compress(data) + c.flush()


def compressed_samples(rng):
    body = rng.choice([b'hello world', b'', b'a' * 500, bytes(range(256)), 'ünï'.encode(), b'{"a":1}' * 20])
    # Truncated streams are left out: whether zlib reports them as failures depends on its decoder state.
    kind = rng.choice(['gzip', 'zlib', 'deflate', 'gzip-name', 'gzip-badcrc', 'gzip-trailing', 'gzip-concat', 'plain', 'zlib1', 'garbage-invalid'])
    if kind == 'gzip':
        return gz(body)
    if kind == 'zlib':
        return _zlib.compress(body, rng.choice([1, 6, 9]))
    if kind == 'deflate':
        return raw_deflate(body)
    if kind == 'gzip-name':
        import io
        buf = io.BytesIO()
        with _gzip.GzipFile(filename='name.txt', mode='wb', fileobj=buf, mtime=0) as f:
            f.write(body)
        return buf.getvalue()
    if kind == 'gzip-trunc':
        return gz(body)[:max(3, len(gz(body)) - rng.randint(1, 12))]
    if kind == 'zlib-trunc':
        body = body if body != bytes(range(256)) else b'hello'
        z = _zlib.compress(body)
        return z[:max(3, len(z) - rng.randint(1, 6))]
    if kind == 'gzip-badcrc':
        g = bytearray(gz(body))
        g[-8] ^= 0xFF
        return bytes(g)
    if kind == 'gzip-trailing':
        return gz(body) + b'garbage'
    if kind == 'gzip-concat':
        return gz(body) + gz(b'second')
    if kind == 'garbage-invalid':
        return rng.choice([b'\\x1f\\x8bxxxx', b'\\x78\\x9cxxxx\\xff\\xff\\xff', b'\\x78\\xdagarbage!', b'\\x1f\\x8b\\x08\\x00garbage-bytes'])
    if kind == 'magic-garbage':
        return rng.choice([b'\x1f\x8b', b'\x1f\x8bxxxx', b'\x78\x9cxxxx', b'\x78\x01', b'\x78\xdagarbage', b'\x1f\x8b\x08\x00garbage', b'PK\x03\x04' + bytes(30)])
    if kind == 'zlib1':
        return _zlib.compress(body, 1)
    if kind == 'gzip-hdronly':
        return gz(body)[:10]
    return rng.choice([b'plain text', b'  ', b'', b'\x1f', b' \x1f\x8b', body])


def chunked_samples(rng):
    parts = [b'hello', b' world', b'x' * 20, b'', b'a\r\nb']
    chunks = [rng.choice(parts) for _ in range(rng.randint(0, 3))]
    ext = rng.choice(['', ';ext', ';ext=val', ';ext="q v"', ';a=b;c', ';a=1;b=2'])
    out = b''.join(format(len(c), 'x').encode() + ext.encode() + b'\r\n' + c + b'\r\n' for c in chunks)
    tail = rng.choice([b'0\r\n\r\n', b'0\r\n', b'0', b'', b'0\r\nTrailer: x\r\n\r\n', b'zz\r\n'])
    sample = rng.choice([out + tail, out + tail, b'plain', b'5\r\nhello\r\n', b'5\r\nhel', b'A\r\n0123456789\r\n0\r\n\r\n', b'0\r\n\r\n', b'ff\r\nshort', b'\r\n', b' 5\r\nhello\r\n0\r\n',
                         b'5;x\r\nhello\r\n0\r\n\r\n', b'5 \r\nhello', b'G\r\nx', b'00005\r\nhello\r\n0\r\n\r\n', b'5\nhello'])
    return sample


def response_samples(rng):
    status = rng.choice(['HTTP/1.1 200 OK', 'HTTP/1.0 404 Not Found', 'HTTP/1.1 302 Found', 'http/1.1  500 x', 'HTTP/2 200', 'HTTP/1.1', 'garbage', '', 'HTTP/1.1 204', 'HTTP/1.9 301 Moved'])
    headers = rng.sample(['Content-Type: text/html', 'Set-Cookie: a=b', 'Set-Cookie: c=d; Path=/', 'Content-Length: 5', 'Connection: close', 'X-Folded: a\r\n b\r\n\tc',
                          'Transfer-Encoding: chunked', 'Content-Encoding: gzip', 'NoColon', ' Spaced :  value  ', 'Location: /next', 'X-Empty:', 'UPPER: Case', 'X-A: 1', 'X-A: 2', ':x', 'a:b:c'], rng.randint(0, 5))
    head = '\r\n'.join([status] + headers)
    body = rng.choice([b'', b'body', b'0', b'5\r\nhello\r\n0\r\n\r\n', b'hello', gz(b'zipped'), b'\r\n\r\n', b'a\r\n\r\nb'])
    sep = rng.choice(['\r\n\r\n', '\r\n\r\n', '\r\n\r\n', '\n\n', ''])
    return head.encode() + sep.encode() + body


def static_program(rng, function):
    method = function.split('::')[1]
    n = lambda: rng.choice(NON_STRINGS + [obj('stringable')])
    if method == 'flatten':
        pool = [arr([]), arr([('Accept', '*/*'), ('X', 'y')]), arr([(0, 'a'), (1, 'b')]), arr([('k', None), ('t', True), ('f', False), ('n', 5), ('fl', 1.5)]), arr([('Nested', seq([1]))]),
                obj('traversable'), hx('str'), None, 5, True, obj('plain'), obj('arrayaccess'), {'dict': arr([('A', 'b')])}]
        return {'args': [rng.choice(pool)]}
    if method == 'decode_chunked':
        return {'args': [hx(chunked_samples(rng))]}
    if method in ('decompress', 'compatible_gzinflate'):
        if rng.random() < .1:
            return {'args': [n()]}
        return {'args': [hx(compressed_samples(rng))]}
    options = arr([('blocking', rng.choice([True, True, True, False, 1, 0])), ('filename', rng.choice([False, False, False, hx('out.bin'), None, hx('0')])), ('hooks', {'hooks': True}),
                   ('follow_redirects', False), ('redirected', rng.choice([0, 0, 1, 3])), ('redirects', 10)])
    return {'args': [hx(response_samples(rng)), rng.choice([hx('http://example.com/x'), hx(''), 5, None]), arr([]), arr([]), options]}


def filtered_program(rng, function):
    method = function.split('::')[1]
    data = rng.choice([arr([]), seq([hx('abc'), hx(' pad '), hx('Zed')]), arr([('a', 'x y'), ('b', 'Z')]), arr([(5, 'five'), ('k', 7)]), seq([1, 2])])
    callback = rng.choice([hx('strtoupper'), hx('strrev'), hx('trim'), {'cb': hx('a')}, None, hx('no_such_function'), 5, hx('')])
    if method == '__construct' and rng.random() < .3:
        data = rng.choice([None, 5, hx('str'), obj('plain'), obj('traversable'), True])
    ops = []
    for _ in range(rng.randint(0, 3)):
        ops.append([rng.choice(['collect', 'collect', 'wakeup', 'unserialize', 'native'])])
    ops.insert(rng.randint(0, len(ops)), {'__construct': ['collect'], 'current': ['collect'], '__wakeup': ['wakeup'], 'unserialize': ['unserialize'], '__unserialize': ['native']}[method])
    return {'filtered': [data, callback], 'ops': ops}


MISC_TEXT = ['', ' ', 'a', ' a  b\tc\nd\x0be\x0cf\rg ', 'plain text', 'x<!-- c -->y', '<!-- a --><!-- b -->z', '<!-- unterminated', 'a<!--b-->c<!--d', '<!---->', '<!-- -- -->', 'a -->b',
             'John (comment) Doe', 'a (b (c) d) e', 'a \\(not) b', '(first) text', '(', ')', 'a)b', 'x (y', '(a)(b)(c)', 'x\\', '\\(', 'a (b \\) c) d', 'ünï', 'http://example.com', 'https://x.test/a?b=c', 'HTTP://X.TEST',
             'ftp://x', 'httpx://x', ' http://x', 'text/html; charset=UTF-8', 'text/html', ';charset', '; a', ' a ; b ', 'a=1&b=2', 'a=1&a=2&b', 'a%20b=c%26d&e', '&&', '=', 'a=', '=b', 'a[]=1&a[]=2',
             '%41%7e%5f%2D%zz', '\x80\x81\x93\x94\xa0\xff abc', '\xe2\x82\xac', '\x9f']
PERCENT = ['%41', '%7e', '%7E', '%5f', '%2f', '%2F', '%30', '%20', '%7f', '%ff', '%2d', '%2e', '%5a', '%61', '%7a', '%00']


URL_BASES = ['http://example.com/a/b/c?x=1#f', 'https://user:pw@example.org:8080/dir/file.html?q=1', 'http://example.com', 'http://example.com/', 'ftp://ftp.example.net/pub/file.txt', 'file:///etc/hosts',
             'http://EXAMPLE.com/%7Euser/a%2fb?q=%7e', 'mailto:someone@example.com', '/relative/only', 'no-scheme.example.com/path', '', 'http://[::1]/x', 'http://[2001:db8::1]:80/y', 'urn:isbn:0451450523',
             'http://example.com/a/./b/../c', 'http://xn--bcher-kva.example/', 'http://bücher.example/ü?é#è', 'HTTP://Example.COM:80/', 'http://example.com:/p', 'tel:+1-816-555-1212',
             'http://example.com/a b', 'javascript:alert(1)', '//cdn.example.com/lib.js', 'http://a.b/c?d', 'http://a.b/c#', 'http://user@host/', 'http://@host/', 'http://:pw@host/', 'http://host:99999/']
URL_RELS = ['', 'x', '../x', './x', '/abs', '//other.example/y', '?q=2', '#frag', 'http://other.example/z', 'sub/dir/../file', '../../../../toohigh', 'a/b/c/../../d', '.', '..', 'x?y#z', 'mailto:a@b.c',
            '%7Euser', 'café', 'a b', 'HTTP://UP.example/PATH', 'ftp://f/g', 'x:y', '1x:y', ':x', '[bad', 'a%zz', '//host', '//host:8080/p?q#f', 'g;x=1/../y', '/a/./b', '/a/../b', 'http:g', 'http:?y']


def url_value(rng, pool=None):
    pool = pool or URL_BASES + URL_RELS
    return hx(rng.choice(pool))


def misc_url_program(rng, name):
    n = lambda: rng.choice(NON_STRINGS)
    if name == 'absolutize_url':
        if rng.random() < .06:
            return {'args': [n(), url_value(rng)] if rng.random() < .5 else [url_value(rng), n()]}
        return {'args': [url_value(rng, URL_RELS + URL_BASES), url_value(rng, URL_BASES)]}
    if name in ('parse_url', 'normalize_url'):
        return {'args': [url_value(rng) if rng.random() < .94 else n()]}
    if name == 'compress_parse_url':
        parts = [hx(rng.choice(['', 'http', 'https', 'HTTP', 'ftp', 'feed', '1x', 'a b', 'mailto'])), hx(rng.choice(['', 'example.com', 'user:pw@host:80', 'HOST:8080', '[::1]', 'bücher.example', 'a b', ':'])),
                 hx(rng.choice(['', '/a/b', 'rel/path', '/a/./b/../c', '/%7e', '/a b', '//x', '/'])), hx(rng.choice(['', 'x=1', 'q=%7e&r', 'a b'])), rng.choice([hx(''), hx('frag'), None, hx('a b'), hx('%7e')])]
        return {'args': parts[:rng.choice([0, 1, 2, 3, 4, 5, 5, 5])] if rng.random() < .95 else [n()]}
    if name == 'fix_protocol':
        urls = ['http://example.com/feed', 'https://example.com/feed.xml', 'feed://example.com/rss', 'feed:http://example.com/rss', 'example.com/feed', 'ftp://example.com/x', 'podcast://example.com/p',
                'itpc://example.com/p', 'webcal://example.com/c', '', '/no-such-wprs-path-xyz', '/', 'no-such-wprs-file.xml', 'HTTP://UPPER.example.com/', 'localhost', 'example.com:8080/feed?x=1#f',
                'http://example.com/feed?x=1#f', '//example.com/feed', 'feed://', 'x', 'urn:x:y', 'a b/c', 'ü.example/f']
        args = [hx(rng.choice(urls))]
        if rng.random() < .75:
            args.append(rng.choice([1, 2, 3, 4, 0, 5, -1, hx('2'), 2.0, 3.0, True, None, hx('x'), seq([])]))
        return {'args': args}
    if name == 'array_merge_recursive':
        def tree(depth):
            out = []
            for _ in range(rng.randint(0, 3)):
                key = rng.choice([hx('a'), hx('b'), hx('c'), 0, 1, 2, hx('0'), hx('10'), hx('')])
                if depth < 2 and rng.random() < .35:
                    out.append((key, tree(depth + 1)))
                else:
                    out.append((key, rng.choice([hx('v'), 1, 2.5, True, None, hx(''), seq([hx('x')])])))
            return arr(out)
        if rng.random() < .07:
            return {'args': [n(), tree(0)] if rng.random() < .5 else [tree(0), n()]}
        return {'args': [tree(0), tree(0)]}
    if name == 'element_implode':
        def attribs():
            items = []
            for _ in range(rng.randint(0, 3)):
                key = rng.choice([hx('href'), hx('CLASS'), hx('Title'), hx('data-x'), hx('')]) if rng.random() < .95 else rng.choice([0, 1])
                data = rng.choice([hx('v'), hx('a "q" <b> & c'), hx(''), hx("it's"), hx('café'), hx(b'\xff\xfe'), hx('x&amp;y')]) if rng.random() < .93 else rng.choice([None, 5, 1.5, True])
                items.append((key, arr([('data', data)]) if rng.random() < .95 else arr([])))
            return arr(items)
        element = [('tag', hx(rng.choice(['a', 'div', 'IMG', 'x-y', '']))), ('attribs', attribs()), ('self_closing', rng.choice([True, False, None, 0, 1, hx(''), hx('0'), hx('x')])),
                   ('content', rng.choice([hx(''), hx('inner <b>text</b>'), hx('café'), None, 5]))]
        if rng.random() < .1:
            element = rng.sample(element, rng.randint(0, 3))
        return {'args': [arr(element) if rng.random() < .95 else n()]}
    if name == 'atom_10_content_construct_type':
        types = ['text', 'html', 'xhtml', 'TEXT', ' Html ', 'text/plain', 'text/html', 'application/xhtml+xml', 'application/xml', 'image/svg+xml', 'application/json', '', 'x/xml', '+xml', '/xml', 'xml', 'Text/X', 'a+XML']
        inner = [('type', hx(rng.choice(types)))] if rng.random() < .85 else ([('type', rng.choice([None, 5, 1.5, True, seq([])]))] if rng.random() < .5 else [])
        attribs = arr([('', arr(inner))] if rng.random() < .93 else [('x', arr(inner))])
        return {'args': [attribs if rng.random() < .96 else rng.choice([hx('str'), None, 5, seq([])])]}
    if name == 'is_isegment_nz_nc':
        pool = ['abc', 'a-b_c.d~e', 'café', '%41', '%4', '%zz', '%4a', '%4A', '', 'a b', 'a/b', 'a:b', 'a?b', 'a#b', ' ', '\u009f', '퟿' if False else '퟾', '豈', '﷏', '﷐', 'ﷰ', '￯', '￰',
                '\U00010000', '\U0001fffd', '\U0001fffe', '\U000e0000', '\U000e1000', '\U000efffd', '\U000effff', 'a\n', 'a\n\n', '\n', 'a@b', "a'b", 'a!b$c&d(e)f*g+h,i;j=k', '[x]', '{x}', 'a\\b', '%41%42', 'a%', '%%41']
        if rng.random() < .1:
            return {'args': [hx(rng.choice([b'\xff', b'a\xc3', b'\xed\xa0\x80', b'abc\xff']))]}
        return {'args': [hx(rng.choice(pool))]}
    if name == 'url_remove_credentials':
        pool = ['http://user:pw@example.com/x', 'https://u:p@h/', 'HTTP://U:P@H/', 'http://user@example.com/', 'http://:pw@example.com/', 'http://user:@example.com/', 'ftp://u:p@h/', 'http://u:p@h:80@x/', 'http://u:p/q@h/',
                'http://a:b:c@h/', 'http://a:b@c@h/', 'http://u:p@', 'http://u:p@@h', 'no url', '', 'https://user:pass@sub.example.com:8080/path?x=y#z', ' http://u:p@h/', 'http://u:p@h/\nhttp://v:q@i/', 'httpx://u:p@h/', 'http//u:p@h']
        return {'args': [hx(rng.choice(pool)) if rng.random() < .95 else n()]}
    if name == 'encoding':
        pool = ['UTF-8', 'utf8', 'ISO-8859-1', 'iso_8859_1', 'latin1', 'Latin-1', 'ISO 8859-15', 'windows-1252', 'CP1252', 'cp-1252', 'us-ascii', 'ASCII', 'Shift_JIS', 'sjis', 'EUC-KR', 'GB2312', 'Big5', 'KOI8-R',
                'UTF-16LE', 'utf16', 'iso-8859-01', 'iso-8859-001', 'x-sjis', 'ISO-2022-JP', 'macintosh', 'mac roman', 'bogus-charset', '', '0', '00', 'a0', 'a00b', 'windows-1250', 'windows1250', 'Windows 125 0', 'ibm037',
                'IBM-037', 'cp037', 'ebcdic-cp-us', 'adobe standard encoding', 'T.61', 'koi8_r', 'tis-620', 'viscii', 'é', 'utf-8é', 'unicode-1-1-utf-7', 'utf7']
        return {'args': [hx(rng.choice(pool)) if rng.random() < .96 else n()]}
    raise KeyError(name)


MISC_URL_FUNCS = {'absolutize_url', 'parse_url', 'compress_parse_url', 'normalize_url', 'fix_protocol', 'array_merge_recursive', 'element_implode', 'atom_10_content_construct_type', 'is_isegment_nz_nc',
                  'url_remove_credentials', 'encoding'}


def misc_program(rng, function):
    name = function.split('::')[1]
    if name in MISC_URL_FUNCS:
        return misc_url_program(rng, name)
    n = lambda: rng.choice(NON_STRINGS)
    if name == 'codepoint_to_utf8':
        pool = [0, 1, 0x41, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xd800, 0xffff, 0x10000, 0x10ffff, 0x110000, -1, -1000, 2**31, hx('65'), hx('x'), None, 1.5, 65.0, True, seq([])]
        return {'args': [rng.choice(pool)]}
    if name == 'time_hms':
        pool = [0, 1, 59, 60, 61, 599, 600, 3599, 3600, 3661, 36000, 86399, 90061, 1_000_000, -1, -61, -3600, -3661, hx('125'), hx('x'), None, 5.0, 5.5, True, seq([])]
        return {'args': [rng.choice(pool)]}
    if name in ('atom_03_construct_type', 'atom_10_construct_type'):
        def attrs():
            inner = []
            if rng.random() < .8:
                inner.append(('type', rng.choice(['text', 'TEXT', ' html ', 'text/plain', 'text/html', 'xhtml', 'application/xhtml+xml', 'unknown', '', 'Text/Plain'])))
            if rng.random() < .5:
                inner.append(('mode', rng.choice(['base64', ' BASE64 ', 'xml', 'escaped', ''])))
            return arr([('', arr(inner))] if rng.random() < .93 else [('x', arr(inner))])
        return {'args': [rng.choice([attrs(), attrs(), attrs(), arr([]), hx('str'), None])]}
    if name == 'percent_encoding_normalization':
        m = rng.choice(PERCENT)
        return {'args': [arr([(0, m), (1, m[1:])])]}
    if name == 'windows_1252_to_utf8' and rng.random() < .5:
        return {'args': [hx(bytes(rng.randrange(256) for _ in range(rng.randint(0, 12))))]}
    if rng.random() < .08:
        return {'args': [n()]}
    return {'args': [hx(rng.choice(MISC_TEXT))]}


GETID3_UTF8 = ['', 'a', 'AZ', 'Hello', 'caf\u00e9', '\u20ac', '\U0001f600', 'a\u00e9\u20ac\U0001f600z', '\u0100\u07ff\u0800\uffff', '\x7f\x00']
GETID3_RAW = [b'\x80', b'\xbf', b'\xc3', b'\xe2\x82', b'\xf0\x9f\x98', b'\xf8\x88\x80\x80\x80', b'\xff', b'\xfe\xff', b'\xff\xfe', b'\xc0\x80', b'\xed\xa0\x80']
GETID3_UTF16 = [b'\xfe\xff\x00A\x00B', b'\xff\xfeA\x00B\x00', b'\x00A\x00B', b'A\x00B\x00', b'\xfe\xff', b'\xff\xfe', b'\xfe\xff\x00', b'\xff\xfeA', b'\xfe\xff\x20\xac\xd8\x3d\xde\x00',
                b'\xff\xfe\xac\x20\x3d\xd8\x00\xde', b'\xfe\xff\x01\x00\x00\xe9\xff\xff', b'\xfe\xfe\xff\xff', b'\xff\xff\xfe\xfe', b'\xfe\xff\xfe\xff', b'\xff\xfe\xff\xfe']
GETID3_ODD = [None, True, False, 0, 5, -3, 65, 1.5, 12345, 99999, hx('12'), hx('abc'), hx('0'), seq([]), seq([hx('a')])]
GETID3_NUMS = [0, 1, 2, 7, 65, 127, 128, 255, 256, 257, 1000, 2047, 2048, 65535, 65536, 70000, 0x10ffff, 0x110000, 16777215, 16777216, 2**31 - 1, 2**31, 2**32 - 1, 2**32, 2**32 + 7,
               2**40 + 12345, 2**53, 2**53 + 1, 2**62, 2**62 + 2**61, 2**63 - 1, -1, -2, -128, -255, -256, -65536, -2**31, -2**62]
GETID3_FLOATS = [0.0, 0.5, -0.5, 1.5, -1.5, 65.0, 65.5, 255.9, 256.0, 1e5, 1e10, 123456789.75, 4.5e15, 9007199254740992.0, 1e18, 9.2e18, 9.223372036854775808e18, 1.5e19, 1.8446744073709552e19,
                 1e20, 1e30, 1e300, -1e5, -9.223372036854775808e18, -1e19, -1e300, 1e-9, -1e-9]


def getid3_string(rng):
    kind = rng.random()
    if kind < .25:
        return hx(rng.choice(GETID3_UTF8))
    if kind < .35:
        return hx(rng.choice(GETID3_RAW))
    if kind < .55:
        return hx(rng.choice(GETID3_UTF16))
    if kind < .65:
        return hx(rng.choice(GETID3_RAW) + rng.choice(GETID3_UTF16))
    return hx(bytes(rng.choice([0, 0xff, 0x80, 0x7f, rng.randrange(256)]) for _ in range(rng.choice([0, 1, 2, 2, 3, 4, 5, 8, 8, 9, 10]))))


def getid3_flag(rng):
    return rng.choice([False, True, 0, 1, None, hx(''), hx('0'), hx('x'), 2, 0.0, 1.5])


def getid3_number(rng, floats=True):
    kind = rng.random()
    if kind < .6:
        return rng.choice(GETID3_NUMS)
    if kind < .85 and floats:
        return rng.choice(GETID3_FLOATS)
    return rng.choice([None, True, False, hx('300'), hx('65.5'), hx(' 7'), hx('1e3')])


def getid3_program(rng, function):
    name = function.split('::')[1]
    if name == 'ksort_recursive':
        def tree(depth):
            keys = rng.sample(['b', 'a', 'c', 'B', 'A', '10', '9', 'x1', 'x10', 'x2', '', '1.5', '05', ' 1', 'abc', 'Z', 'z'], rng.randint(0, 5))
            if rng.random() < .5:
                keys = [int(k) if k.isdigit() and str(int(k)) == k else k for k in keys]
            if rng.random() < .3:
                keys += rng.sample([3, 1, 2, 7, 0, -1], rng.randint(0, 3))
            out = []
            for k in dict.fromkeys(keys):
                v = tree(depth + 1) if depth < 2 and rng.random() < .35 else rng.choice([1, hx('v'), None, True, 1.5])
                out.append((k, v))
            return arr(out)
        value = tree(0) if rng.random() < .94 else rng.choice([None, 5, hx('abc'), True])
        return {'byref': {'args': [value]}}
    if name == 'safe_inc':
        var = rng.choice([None, 0, 5, -3, 2**62, 2**63 - 1, 1.5, True, False, hx('7'), hx('1.5'), hx(''), hx('abc'), hx(' 3'), seq([]), 'unset'])
        inc = rng.choice([1, 2, -1, 0, 2**62, 1.5, hx('3'), None, True, hx('x'), seq([1])])
        args = [None if var == 'unset' else var]
        if rng.random() < .7:
            args.append(inc)
        return {'byref': {'args': args}}
    if name in ('BigEndian2Int', 'LittleEndian2Int'):
        value = getid3_string(rng) if rng.random() < .93 else rng.choice(GETID3_ODD)
        args = [value] + ([getid3_flag(rng), getid3_flag(rng)] if name == 'BigEndian2Int' else [getid3_flag(rng)])
        return {'args': args[:rng.choice([1, 2, len(args), len(args)])]}
    if name in ('BigEndian2String', 'LittleEndian2String'):
        args = [getid3_number(rng), rng.choice([1, 2, 3, 4, 8, 9, 0, -1, 16]), getid3_flag(rng)]
        if name == 'BigEndian2String':
            args.append(getid3_flag(rng))
        return {'args': args[:rng.choice([1, 2, len(args), len(args)])]}
    if name in ('CastAsInt', 'trunc', 'intValueSupported'):
        pool = GETID3_NUMS + GETID3_FLOATS + [None, True, False, hx('12'), hx('12.7'), hx('1e3'), hx(' 5'), hx('9223372036854775807'), hx('9223372036854775808'), hx('-9223372036854775808')]
        if name != 'trunc':
            pool += [hx('abc'), hx(''), seq([]), seq([1])]
        return {'args': [rng.choice(pool)]}
    if name == 'iconv_fallback_int_utf8':
        pool = GETID3_NUMS[:30] + [-1, -128, 2**31, 2**40, 2**62] + [65.0, 65.5, 300.7, 1e5, None, True, False, hx('65'), hx('300'), hx('70000')]
        return {'args': [rng.choice(pool)]}
    if name in ('Bin2Dec', 'Bin2String', 'DecimalBinary2Float'):
        bits = hx(''.join(rng.choice('01') for _ in range(rng.choice([0, 1, 2, 3, 7, 8, 9, 15, 16, 24, 32, 52, 62, 63, 64, 65, 70, 100]))))
        odd = rng.random()
        if odd < .1:
            value = rng.choice([hx('102'), hx('9'), hx('99999999'), hx('1x1'), hx('-1'), hx(' 1'), hx('1.1'), hx('\x01'), 0, 1, 101, 5.5, None, True, False, seq([]), seq([hx('1')])])
        elif odd < .2:
            value = hx('1' * rng.choice([62, 63, 64, 65, 70]))
        else:
            value = bits
        if name == 'Bin2Dec':
            return {'args': [value] + ([getid3_flag(rng)] if rng.random() < .6 else [])}
        return {'args': [value]}
    if name == 'Dec2Bin':
        pool = GETID3_NUMS + GETID3_FLOATS + [None, True, False, hx('300'), hx('65.5'), hx(' 7'), hx('7 '), hx('1e3'), hx('abc'), hx(''), hx('0x1f'), hx('5x'), seq([]), seq([1]), obj('plain')]
        pool = [v for v in pool if v not in (1e300, -1e300, 1e30)] + [1e300, 1e30]
        return {'args': [rng.choice(pool)]}
    if name in ('BigEndian2Bin', 'LittleEndian2Bin', 'trimNullByte', 'FixedPoint8_8', 'FixedPoint16_16', 'FixedPoint2_30'):
        value = getid3_string(rng) if rng.random() < .9 else rng.choice(GETID3_ODD)
        if name == 'trimNullByte' and rng.random() < .5:
            value = hx(b'\x00' * rng.randint(0, 3) + bytes(rng.choice([0, 65, 66, 0xff]) for _ in range(rng.randint(0, 4))) + b'\x00' * rng.randint(0, 3))
        return {'args': [value]}
    if name == 'SafeDiv':
        pool = [0, 1, -1, 7, 10, 255, 2**31, 2**62, -2**62, 1.5, -2.5, 0.0, 1e300, 0.1, hx('4'), hx('0'), hx('0.0'), hx(' 0'), hx('2.5'), hx('1e2'), hx('abc'), hx(''), hx('5x'),
                None, True, False, seq([]), seq([1]), hx('-9223372036854775808'), -2**63 + 1]
        args = [rng.choice(pool), rng.choice(pool)]
        if rng.random() < .4:
            args.append(rng.choice([None, hx('fallback'), -1, 1.5, seq([1]), False]))
        return {'args': args}
    if name == 'DecimalizeFraction':
        pool = ['1/2', '3/4', '10/0', '10/1', '7', '', '/', '5/', '/5', '1/2/3', 'a/b', '12abc/4', '9/0.0', '9/ 0', '1.5/2', '-3/4', ' 8/2', '4/-2', '1/0.5', '9223372036854775807/1', '1/1e1', '0/0']
        return {'args': [hx(rng.choice(pool)) if rng.random() < .9 else rng.choice([None, 5, 1.5, True, seq([])])]}
    if name == 'DateMac2Unix':
        pool = [0, 2082844800, 2082844801, 3000000000, 1, -1, 2**31, 2**62, 2**63 - 1, -2**62, -2**63 + 1, 1.5, 2082844800.5, 1e10, 1e19, -1e19, None, True, False, hx('2082844900'), hx('1.5'), hx('5x'),
                hx('abc'), hx(''), hx(' 7'), seq([])]
        return {'args': [rng.choice(pool)]}
    if name == 'PlaytimeString':
        pool = [0, 1, 59, 60, 61, 3599, 3600, 3601, 3661, 86399, 86400, 100000, 359999, 1e6, 12345678, 0.4, 0.5, 0.6, 59.5, 59.4, 3599.5, 3599.4, 3600.5, 61.49, 90.5, 119.5, 1.5, 2.5, -1, -60, -3661, -0.4, -0.5, -0.6,
                -59.5, -3599.5, 1e12, 1e15, 1e18, 1e19, 2**62, -2**62, 2**63 - 1, None, True, False, hx('3661'), hx('59.5'), hx('-61'), hx(' 5'), hx('abc'), hx('5x'), hx(''), seq([])]
        return {'args': [rng.choice(pool)]}
    if name in ('RGADnameLookup', 'RGADoriginatorLookup'):
        pool = [0, 1, 2, 3, 4, -1, 100, 1.0, 1.5, 2.9, -0.5, True, False, None, hx('0'), hx('1'), hx('2'), hx('3'), hx('01'), hx(' 1'), hx('1 '), hx('-1'), hx('-0'), hx('1.0'), hx('abc'), hx(''), 2**40]
        return {'args': [rng.choice(pool)]}
    if name == 'RGADadjustmentLookup':
        raws = [0, 1, 5, 10, 123, 511, 512, -5, 1.5, 99.99, 1e20, None, True, False, hx('45'), hx('4.5'), hx('x'), hx(''), hx('12abc'), seq([]), seq([1])]
        signs = [0, 1, 2, -1, 1.0, 1.5, None, True, False, hx('1'), hx('1.0'), hx(' 1'), hx('1 '), hx('0'), hx('x'), hx(''), hx('01'), seq([]), seq([1])]
        return {'args': [rng.choice(raws), rng.choice(signs)]}
    if name == 'RGADgainString':
        codes = [0, 1, 2, 3, 4, 7, 8, -1, 1.0, 1.5, None, True, False, hx('1'), hx('2'), hx('x'), hx(''), hx('3x'), seq([]), 1e30]
        gains = [0, 1, -1, 0.1, -0.1, 0.05, -0.05, 0.04, -0.04, 6.0, -6.0, 51.1, -51.1, 51.15, 100, -100, 1e5, 1e20, 0.123456, None, True, False, hx('2.5'), hx('-2.5'), hx('x'), hx('3x'), hx(''), seq([]), seq([1])]
        return {'args': [rng.choice(codes) if rng.random() < .7 else rng.choice([0, 1, 2]), rng.choice(codes) if rng.random() < .7 else rng.choice([0, 1, 2, 3]), rng.choice(gains)]}
    if name == 'RGADamplitude2dB':
        pool = [1, 0, 0.5, 2, 10, 100, 0.1, 0.001, 1e-300, 1e300, 32768, 1.5, -1, -0.5, 3, 7, 12345.678, None, True, False, hx('10'), hx('0.5'), hx(' 4'), hx('4 '), hx('x'), hx('5x'), hx(''), seq([]), seq([1])]
        return {'args': [rng.choice(pool)]}
    if name == 'ImageExtFromMime':
        pool = ['image/jpeg', 'image/png', 'image/x-icon', 'image/x-ms-bmp', 'image/gif', 'jpeg', 'x-', 'image/', 'image/image/xx-x-jpegjpeg', 'IMAGE/JPEG', 'audio/x-wav', '', 'image/jpeg2000', 'x-image/x-x-', 'ximage/jpeg', 'imagex-/']
        if rng.random() < .1:
            return {'args': [rng.choice([None, 5, 1.5, True, False, seq([hx('image/jpeg'), 5, hx('x-y')]), seq([seq([hx('image/jpeg')]), hx('image/x-a')]), arr([('k', hx('x-image/jpeg'))])])]}
        return {'args': [hx(rng.choice(pool))]}
    if name in ('BigEndian2Float', 'LittleEndian2Float'):
        import struct
        r = rng.random()
        if r < .45:
            value = rng.choice([0.0, -0.0, 1.0, -1.0, 0.5, 3.14159, 1e10, 1e-10, 1e38, 1e-38, 3.4e38, 1.4e-45, 1e300, 5e-324, 2.2250738585072014e-308, float('inf'), float('-inf'), float('nan'), 123456.789, -0.1])
            fmt = rng.choice(['>f', '>d'])
            try:
                raw = struct.pack(fmt, value)
            except OverflowError:
                raw = struct.pack('>f', float('inf'))
            if name == 'LittleEndian2Float':
                raw = raw[::-1]
            return {'args': [hx(raw)]}
        if r < .6:
            exp = rng.choice([0, 1, 0x3fff, 0x4000, 0x7fff, 0x3ffe, 0x4010, 0x0001, 0x8000 | 0x3fff, 0x7ffe, 0x0000])
            frac = rng.choice([0, 1, 0x8000000000000000, 0xc000000000000000, 0xffffffffffffffff, rng.getrandbits(64), 0x7fffffffffffffff])
            raw = struct.pack('>H', exp) + struct.pack('>Q', frac)
            if name == 'LittleEndian2Float':
                raw = raw[::-1]
            return {'args': [hx(raw)]}
        if r < .9:
            return {'args': [hx(bytes(rng.getrandbits(8) for _ in range(rng.choice([0, 1, 2, 3, 4, 4, 5, 8, 8, 8, 10, 10, 12]))))]}
        return {'args': [rng.choice(GETID3_ODD)]}
    if name in ('array_max', 'array_min'):
        keys = ['a', 'b', 'c', 0, 1, 2, 5, 'x', '7', 'k']
        items = []
        for _ in range(rng.choice([0, 1, 2, 3, 4, 6])):
            v = rng.choice([0, 1, -1, 5, 5, 7, 100, -100, 2**40, -2**40, 1.5, -0.5, 7.0, 5.0, 3.25, 1e10, seq([1, 2]), seq([]), arr([('z', 9)])])
            items.append((rng.choice(keys), v))
        data = arr(items) if rng.random() < .5 else seq([v for _, v in items])
        if rng.random() < .04:
            data = rng.choice([None, 5, hx('abc'), False])
        return {'args': [data] + ([rng.choice([True, False, 1, 0])] if rng.random() < .6 else [])}
    if name in ('array_merge_clobber', 'array_merge_noclobber'):
        def mk(depth):
            pairs = []
            for _ in range(rng.choice([0, 1, 2, 3, 4])):
                k = rng.choice(['a', 'b', 'c', 'd', 0, 1, 2, '3', 'x'])
                r = rng.random()
                if depth < 2 and r < .3:
                    v = mk(depth + 1)
                elif r < .4:
                    v = None
                else:
                    v = rng.choice([1, 2, 'one', 'two', 1.5, True, False, 0, '', 's'])
                    if isinstance(v, str):
                        v = hx(v)
                pairs.append((k, v))
            return arr(pairs)
        args = [mk(0), mk(0)]
        if rng.random() < .05:
            args[rng.randrange(2)] = rng.choice([None, 5, hx('a'), False, True])
        return {'args': args}
    if name == 'flipped_array_merge_noclobber':
        def mk():
            vals = [rng.choice(['a', 'b', 'c', 'd', 'e', '1', '2', '10', 'x y', 0, 1, 2, 3, 5, 7, 10]) for _ in range(rng.choice([0, 1, 2, 3, 5]))]
            vals = [hx(v) if isinstance(v, str) else v for v in vals]
            if rng.random() < .5:
                return seq(vals)
            return arr([(rng.choice(['p', 'q', 'r', 4, 5, 6, 'z']), v) for v in vals])
        args = [mk(), mk()]
        if rng.random() < .05:
            args[rng.randrange(2)] = rng.choice([None, 5, hx('a'), False])
        return {'args': args}
    if name == 'CreateDeepArray':
        path = rng.choice(['/path/to/my', 'path/to/my', '///a//b', 'solo', '', '/', '//', 'a/b/', '1/2/3', 'a/0/b', '/10/x', 'p::q::r', '::a::b', 'a.b.c', '.a.b', 'ab|cd|ef', '/a/.b'])
        sep = rng.choice(['/', '/', '/', '.', '::', '|', '/.', ':'])
        if sep == '/.' and '..' in path:
            sep = '/'
        value = rng.choice([hx('file.txt'), 5, 1.5, None, True, seq([1, 2]), hx('')])
        return {'args': [hx(path), hx(sep), value]}
    if name == 'fileextension':
        fn = rng.choice(['file.txt', 'archive.tar.gz', 'noext', '', '.hidden', 'a.', 'a.b.c.d', '...', 'dir.d/file', 'x.TXT', '.', 'one.two.three.four.five', 'a..b'])
        args = [hx(fn)]
        if rng.random() < .6:
            args.append(rng.choice([0, 1, 2, 3, 4, 5, 6]))
        return {'args': args}
    if name == 'mb_basename':
        path = rng.choice(['/a/b/c.txt', 'c.txt', '/a/b/', '/a/b/ ', 'a/b/c.mp3 ', '', '/', '//', ' ', 'dir/', 'x', 'a.b.c', '/a b/c d.e', 'C:\\x\\y', 'a//b//', 'caf\u00e9/\u00fcber.ogg', '/.hidden', 'a/ b'])
        args = [hx(path)]
        if rng.random() < .6:
            args.append(hx(rng.choice(['', '.txt', '.mp3', 'c.txt', 'txt', 'x', '.b.c', 'ber.ogg'])))
        return {'args': args}
    if name == 'PrintHexBytes':
        raw = bytes(rng.choice([0, 1, 9, 10, 31, 32, 38, 39, 34, 60, 62, 65, 97, 126, 127, 128, 200, 255, rng.randrange(256)]) for _ in range(rng.choice([0, 1, 2, 3, 6, 10])))
        args = [hx(raw)]
        if rng.random() < .8:
            args.append(rng.choice([True, False, 1, 0]))
            if rng.random() < .8:
                args.append(rng.choice([True, False, 1, 0]))
                if rng.random() < .8:
                    args.append(rng.choice([hx('UTF-8'), hx('utf-8'), hx('ISO-8859-1'), True, False, hx(''), None, 0, hx('0')]))
        return {'args': args}
    if name in ('MultiByteCharString2HTML', 'recursiveMultiByteCharString2HTML'):
        charset = rng.choice(['ISO-8859-1', 'iso-8859-1', 'utf-8', 'UTF-8', 'utf-16le', 'utf-16be', 'UTF-16BE', 'cp1252', 'windows-1251', 'koi8-r', 'big5', 'euc-jp', 'sjis', '866', 'nope', '', 'ascii'])
        ascii_pool = ['plain', 'a&b', '<tag attr="v">', "it's", 'x > y', '', ' ', '"q"', 'tab\there', 'del\x7f', 'ctl\x01\x1f', 'a b c', '&amp;']
        if charset.lower() == 'utf-8':
            texts = ascii_pool + ['caf\u00e9', '\u20ac100', 'emoji \U0001f600!', '\u00a4', '\u0000x', 'mixed \u00e9\u00e8 <b>', '\u4e2d\u6587']
            texts = [t.encode('utf-8') for t in texts] + [b'\xc3', b'\xe2\x82', b'\xf0\x9f\x98', b'\x80', b'a\xffb', b'\xc3(']
        elif charset.lower() in ('utf-16le', 'utf-16be'):
            texts = [bytes(rng.choice([0, 0x20, 0x41, 0x7e, 0x7f, 0x80, 0xff, rng.randrange(256)]) for _ in range(rng.choice([0, 1, 2, 3, 4, 5, 8]))) for _ in range(4)]
        else:
            texts = [t.encode('latin-1') for t in ascii_pool]
            if charset.lower() in ('iso-8859-1', 'iso8859-1'):
                texts += [bytes([0xa0, 0xa9, 0xe9, 0xff, 0x41, 0x80, 0x9f, 0xc0, 0xd7, 0xf7]), b'caf\xe9 <\xa4> &\xa0']
        text = rng.choice(texts)
        if name == 'MultiByteCharString2HTML':
            first = hx(text)
            if rng.random() < .08 and charset.lower() not in ('utf-16le', 'utf-16be'):
                first = rng.choice([5, 1.5, -3, 100])
            args = [first]
        else:
            leaf = lambda: rng.choice([hx(text), hx(rng.choice(texts)), 5, 1.5, None, True])
            data = rng.choice([hx(text), seq([leaf(), leaf()]), arr([('a', leaf()), ('b', seq([leaf(), arr([('c', leaf())])]))]), 5, None, seq([])])
            args = [data]
        if rng.random() < .85:
            args.append(hx(charset))
        return {'args': args}
    if name == 'Float2BinaryDecimal':
        return {'args': [rng.choice([1.5, -1.5, 0.5, -0.5, 0.1, 0.75, 3.0, 10.0, 255.5, 1234.5678, 1e-5, 0.3, 1e10, 123456789.125, -7.25, 0.001, 2.5, 1e15, 5, -5, 0, 100, 4503599627370496.0, 0.2, -0.1, 1e-10])]}
    if name == 'NormalizeBinaryPoint':
        bits = ''.join(rng.choice('01') for _ in range(rng.choice([1, 2, 3, 5, 8, 12, 30, 60, 80])))
        if '1' not in bits:
            bits += '1'
        dot = rng.random()
        if dot < .1:
            text = bits
        elif dot < .2:
            text = '.' + bits
        elif dot < .3:
            text = bits + '.'
        else:
            cut = rng.randrange(len(bits) + 1)
            text = bits[:cut] + '.' + bits[cut:]
        args = [hx(text)]
        if rng.random() < .8:
            args.append(rng.choice([0, 1, 2, 7, 10, 23, 52, 64, 100]))
        return {'args': args}
    if name == 'Float2String':
        value = rng.choice([1.5, -1.5, 0.5, 0.1, 3.0, 10.0, 255.5, 1234.5678, 1e-5, 0.3, 123456.789, 2.0, 1.0, 100.25, 1e10, 0.007, 8.0, 3.14159, 5, 7, 100, -2, -0.25, -100.5, 1e-3, 65536.0])
        bits = rng.choice([32, 32, 64, 64, 16, 8, 0, hx('32'), hx('64'), True, hx('abc'), None, 128])
        return {'args': [value, bits]}
    value = getid3_string(rng) if rng.random() < .92 else rng.choice(GETID3_ODD)
    args = [value]
    if name in ('iconv_fallback_iso88591_utf8', 'iconv_fallback_iso88591_utf16be', 'iconv_fallback_iso88591_utf16le', 'iconv_fallback_utf8_utf16be',
                'iconv_fallback_utf8_utf16le') and rng.random() < .6:
        args.append(getid3_flag(rng))
    return {'args': args}


MAIL_TEXT = ['', 'plain', 'a\r\nb', 'a\rb', 'a\nb', 'a\n\rb', '\r\n\r\n', '\r\r\n\n', 'trail \r\n\t ', ' \t\r\nlead', 'x\n', 'x\r', 'x\r\n', 'mix\r\nof\rbreaks\nall', 'caf\u00e9 \u20ac', 'tab\there',
             'a=b', 'sp ace', 'q?m_u=d', 'null\x00byte', '\x01\x02ctl', '\x7f', 'a' * 74, 'a' * 76, 'a' * 77, 'b' * 150, 'line1\n' + 'c' * 1000, 'd' * 998, 'd' * 999 + '\r\n', 'd' * 1000, 'e' * 998 + '\r\n' + 'f' * 5,
             'ok\r\n' + 'g' * 999 + '\r\nok', 'h' * 1001 + '\n', 'name <a@b.c>', '"quoted"', "it's", '(x)', '[y]', 'z/w', 'a@b', 'a,b', 'a;b', 'a:b', '<tag>', 'p?q', '\\back', '=?utf-8?B?x?=', 'all !*+/- ok', '#$%&', '~`{|}^']


def mail_text(rng):
    r = rng.random()
    if r < .75:
        return hx(rng.choice(MAIL_TEXT))
    if r < .88:
        return hx(bytes(rng.choice([0, 9, 10, 13, 32, 61, 63, 95, 65, 0x7f, 0x80, 0xe9, 0xff, rng.randrange(256)]) for _ in range(rng.randint(0, 24))))
    return rng.choice([None, True, False, 0, 5, -3, 1.5, 12345])


MAIL_PATHS = ['', 'file.txt', '/a/b/c.tar.gz', 'dir/', 'dir\\sub\\file.docx', 'noext', '.hidden', 'a.b.c', '/', '//', 'a//b', 'C:\\x\\y.PDF', 'file.', 'dir.d/file', '/a/b.c/', 'a/b/.', 'a/b/..', '.', '..',
              'x.JPG', 'x.Jpeg', 'img.png?v=1', 'doc.pdf?download=1&x=2', 'path/to/file.xlsx#frag', 'caf\u00e9/\u00fc.txt', 'a\nb.txt', 'a.txt\nb.pdf', 'trailing/slash/file.zip/', 'a.', 'a..b', 'a b.gif', 'x.tar.GZ', 'x.unknownext',
              'http://example.com/dir/file.mp3', 's3://bucket/key.csv', 'file:///etc/passwd', 'phar://x.phar/y', 'HTTP://x/y', 'a+b.c://x', '1http://x', '://x', 'http:/x', 'http//x', 'x-y.z://q', 'ftp://']


def mail_path(rng):
    r = rng.random()
    if r < .85:
        return hx(rng.choice(MAIL_PATHS))
    return rng.choice([None, True, 0, 5, 1.5, seq([])])


def mail_ext(rng):
    exts = ['', 'jpg', 'JPG', 'png', 'pdf', 'doc', 'docx', 'xlsx', 'zip', 'mp3', 'mp4', 'txt', 'html', 'htm', 'xl', 'js', 'xyz', 'tar', 'gz', ' png', 'png ', '0', '1', 'eml', 'ics', 'svg', 'webp', 'wav', 'avi', 'csv', 'ttf', 'woff2', 'JSON', 'json', 'php', 'exe']
    r = rng.random()
    if r < .9:
        return hx(rng.choice(exts))
    return rng.choice([None, True, 0, 5, seq([])])


def phpmailer_program(rng, function):
    name = function.split('::')[1]
    charsets = ['utf-8', 'UTF-8', 'utf8', 'UTF8', 'iso-8859-1', 'ISO-8859-1', 'latin1', 'us-ascii', 'ASCII', 'windows-1252', 'cp1252', 'bogus', '']
    if name == 'normalizeBreaks':
        args = [mail_text(rng)]
        if rng.random() < .6:
            args.append(rng.choice([hx('\r\n'), hx('\n'), hx('\r'), hx('<br>'), hx(''), None, 5, True, False, 1.5, hx('\n\n')]))
        return {'args': args}
    if name in ('stripTrailingWSP', 'stripTrailingBreaks', 'hasLineLongerThanMax', 'isPermittedPath'):
        if name == 'isPermittedPath':
            return {'args': [mail_path(rng)]}
        return {'args': [mail_text(rng) if rng.random() < .93 else seq([hx('a')])]}
    if name == 'getLE':
        return {'args': []}
    if name == 'quotedString':
        return {'args': [mail_text(rng) if rng.random() < .96 else seq([hx('a')])]}
    if name == 'isShellSafe':
        pool = ['', 'abc', 'a.b-c_d@e', 'with space', 'semi;colon', 'back`tick', '$var', 'a|b', 'a&b', 'a>b', "it's", 'quote"d', 'caf\u00e9', 'ABC123', '/usr/sbin/sendmail', '-bs', 'a\\b', 'tab\t', 'nl\n', '*', '?', '~', '#', '!', '(', ')', '{', '}', '[', ']', '<', '=', '+', ',', ':', '%', '^']
        if rng.random() < .1:
            return {'args': [rng.choice([None, True, 0, 5, 1.5, hx('a\x00b'), seq([]), hx('\x00')])]}
        return {'args': [hx(rng.choice(pool))]}
    if name == 'mb_pathinfo':
        args = [mail_path(rng)]
        if rng.random() < .8:
            args.append(rng.choice([1, 2, 4, 8, 15, 0, 3, None, True, False, hx('dirname'), hx('basename'), hx('extension'), hx('filename'), hx('DIRNAME'), hx('x'), hx('1'), hx('4'), 1.0, 4.0, 5, -1, seq([])]))
        return {'args': args}
    if name == '_mime_types':
        return {'args': [mail_ext(rng)] if rng.random() < .95 else []}
    if name == 'filenameToType':
        return {'args': [mail_path(rng)]}
    inst = {}
    if name == 'hasMultiBytes':
        inst['CharSet'] = hx(rng.choice(charsets))
        return {'inst': inst, 'args': [mail_text(rng)]}
    if name == 'headerLine':
        return {'inst': inst, 'args': [mail_text(rng), mail_text(rng)]}
    if name == 'encodeQ':
        args = [mail_text(rng)]
        if rng.random() < .85:
            args.append(rng.choice([hx('text'), hx('phrase'), hx('comment'), hx('PHRASE'), hx('Comment'), hx(''), hx('other'), None, 5, seq([])]))
        return {'inst': inst, 'args': args}
    if name == 'encodeString':
        args = [mail_text(rng) if rng.random() < .95 else seq([hx('a')])]
        if rng.random() < .9:
            args.append(rng.choice([hx('base64'), hx('BASE64'), hx('7bit'), hx('8bit'), hx('binary'), hx('quoted-printable'), hx('Quoted-Printable'), hx('xyz'), hx(''), None, 5, True]))
        return {'inst': inst, 'args': args}
    return {'inst': inst, 'args': [mail_text(rng) if rng.random() < .96 else seq([hx('a')])]}


# Characters for Q-encoded text: ASCII, Latin-1, BMP and astral.
MAIL_CHARS = ['a', 'b', 'Z', '0', '9', ' ', '.', '-', '!', '*', '+', '/', '=', '?', '_', '(', ')', '"', '\u00e9', '\u00fc', '\u00df', '\u20ac', '\u4e2d', '\u6587', '\U0001f600', '\U0001f4a9', '\u0416']


def q_text(rng, min_chars=1, max_chars=60, spaces=True):
    """Valid UTF-8 text, Q-encoded the way PHPMailer encodes it: every byte of a non-ASCII character as =XX."""
    out = []
    for _ in range(rng.randint(min_chars, max_chars)):
        ch = rng.choice(MAIL_CHARS) if rng.random() < .5 else rng.choice('abcdefghijklmnopqrstuvwxyz')
        if ch == ' ' and not spaces:
            ch = '_'
        if ord(ch) > 127 or ch in '=?_':
            out.append(''.join('=%02X' % b for b in ch.encode()))
        else:
            out.append(ch)
    return ''.join(out)


def mail_header_text(rng, charset):
    """Header text valid for the charset."""
    r = rng.random()
    utf8 = charset.lower() in ('utf-8', 'utf8')
    if r < .25:
        return rng.choice(['', 'Hello', 'Subject line', 'A "quoted" name', 'Back\\slash', 'a@b.c', 'Plain, with: punctuation;', 'semi;colon', 'tab\there', 'a\r\nb', 'x(y)z', '!#$%&\'*+/=?^_`{|}~ -', 'caf\u00e9',
                           'Ren\u00e9e O\'Brien', '\u4e2d\u6587 title', '\U0001f600 party', 'null\x00char', 'ctl\x01\x02', '\x7f'] if utf8 else
                          ['', 'Hello', 'Subject line', 'A "quoted" name', 'Back\\slash', 'a@b.c', 'tab\there', 'a\r\nb', 'x(y)z', '!#$%&\'*+/=?^_`{|}~ -', 'ctl\x01\x02', '\x7f']).encode(charset if utf8 else 'latin-1', 'replace')
    if r < .5:
        n = rng.choice([10, 40, 60, 62, 63, 64, 70, 100, 200, 500, 990, 1000, 1200])
        base = rng.choice(['abcdefghij', 'word ', 'x', 'caf\u00e9 ' if utf8 else 'xx ', '\u4e2d' if utf8 else 'y'])
        return (base * n)[:n].encode('utf-8' if utf8 else 'latin-1', 'replace')
    if r < .8:
        chars = [rng.choice(MAIL_CHARS) for _ in range(rng.randint(1, 40))]
        text = ''.join(chars)
        return text.encode('utf-8') if utf8 else text.encode('latin-1', 'replace')
    if utf8:
        return ''.join(rng.choice(MAIL_CHARS + ['\x00', '\x07', '\x1f', '\x7f']) for _ in range(rng.randint(1, 30))).encode()
    return bytes(rng.choice([0, 7, 9, 10, 13, 32, 34, 40, 65, 0x7f, 0x80, 0xe9, 0xff, rng.randrange(256)]) for _ in range(rng.randint(1, 30)))


MAIL_CHARSETS = ['utf-8', 'UTF-8', 'iso-8859-1', 'us-ascii', 'windows-1252']
MAIL_POSITIONS = ['text', 'phrase', 'comment', 'TEXT', 'Phrase', 'COMMENT', '', 'other']


MAILER_ADDR_OK = ['a@example.com', 'User@Example.COM', 'first.last@sub.example.org', '"quoted local"@example.com', 'a+b@example.co.uk', 'x@[192.168.0.1]', 'x@[IPv6:2001:db8::1]',
                  'a_b-c@d-e.fr', 'a@b.cc', 'o\'brien@example.ie', 'A@EXAMPLE.COM', 'a@example.com', 'test@xn--nxasmq6b.example', '!#$%&*+/=?^_`{|}~-@example.org', 'a.b@c.d.e.fg']
MAILER_ADDR_BAD = ['', 'no-at', '@x.com', 'a@', 'a@b', 'a b@c.com', 'a@b..com', '.a@b.com', 'a.@b.com', 'a@-b.com', 'a@b-.com', 'a\nb@c.com', 'a@c.com\r\n', 'a@b.c1', 'x@[999.1.1.1]',
                   'a@' + 'b' * 64 + '.com', 'a' * 65 + '@x.com', ' a@example.com ', '  ', 'a@@b.com', 'a@b@c.com', '"unterminated@example.com', 'a@example.com.', '<a@b.com>']
MAILER_ADDR_UNICODE = ['\u00e4@example.com', 'a@ex\u00e4mple.com', 'j\u00fcrgen@m\u00fcnchen.de', '\u7528\u6237@\u4f8b\u3048.jp', 'a@\u00e9.com', 'x@y.\u4e2d\u6587']
MAILER_NAMES = ['', 'Joe', 'Joe\r\nBcc: x', '  Spaced  ', 'Jos\u00e9', 'a"b', 'x\ny', 'N', '0', None, 5, True, 1.5]
MAILER_HEADER_NAMES = ['X-Custom', 'X-A: val', 'X-B:', ':v', '', '0', ' X-Pad : v ', 'Bad\r\nName', 'N', 'a:b:c', 'X-Num: 5', 'x-custom', 'X-C : v1', 'X-C']
MAILER_HEADER_VALUES = [None, 'v', ' padded ', 'a\r\nb', '', '0', 'v1', 'V1', '5', '05', '1e1', '10']
MAILER_KINDS = ['to', 'cc', 'bcc', 'Reply-To', 'TO', 'reply-to', 'x', '', 'Cc']
MAILER_ENCODINGS = ['base64', '7bit', '8bit', 'binary', 'quoted-printable', 'BASE64', 'Quoted-Printable', 'x', '', '7BIT', ' base64', 'base64 ']
MAILER_FILE = 'harness/fixtures/mailer-attachment'
MAILER_PATHS = [MAILER_FILE, MAILER_FILE, '/nonexistent/file.txt', 'http://example.com/a.txt', 'ftp://x/y', f'file:///{MAILER_FILE}', '', '\\\\server\\share\\a.txt', 'harness/fixtures', 'relative/missing.png',
                'C:\\x\\y.gif', MAILER_FILE + '\x00x', 'a+b.c-d://x', '1http://x']
MAILER_FILES = ['a.txt', 'b.PDF', 'archive.tar.gz', 'noext', '', 'dir/sub/c.png', 'x.unknownext', 'a?b.jpg', '/p/q/r.jpeg', '.hidden', 'logo.GIF', 'a.b.c.html']
MAILER_TYPES = ['', '', 'text/plain', 'application/x-custom', 'image/png']
MAILER_DISPOSITIONS = ['attachment', 'inline', 'x', '', 'ATTACHMENT']
MAILER_CIDS = ['cid1', '', 'a@b', 'logo', 'cid1', 0, None]
MAILER_LANGS = ['en', 'de', 'EN', 'pt_br', 'br', 'cz', 'zh_cn', 'xx', '', 'english', 'en_US', 'de\n', 'fr_ca', 'sr_latn_rs', 'nb', 'no', 'am', 'a', 'abc', 'dk', 'zh-cn']
MAILER_SENDMAIL = ['/usr/sbin/sendmail -t -i', '/usr/local/bin/msmtp -t', '/usr/sbin/sendmail -oi -t -f me@x.com', '/var/qmail/bin/qmail-inject -a', 'sendmail -f', 'sendmail -f -t',
                   'sendmail -fx@y.z -i', '', ' ', '/x/y/SENDMAIL -t', 'qmail-inject', '/bin/true -f a -f b', 'sendmail\t-t  -i', 'sendmail -f -x', ' sendmail -t ', 'cmd -i -oi -t', 'cmd -x -y z',
                   'cmd -f', 'cmd -f  addr', 'cmd\x0cx', '\x0cx y', 'a -f', 'a -fq -f']
MAILER_PROPS = ['CharSet', 'Encoding', 'ContentType', 'Mailer', 'WordWrap', 'AltBody', 'Body', 'Subject', 'Sender', 'From', 'message_type', 'UseSMTPUTF8', 'XMailer', 'nonexistent', 'Port',
                'exceptions', 'error_count', 'validator', 'LE', 'ErrorInfo', 'boundary']


def mailer_text(rng, pool):
    v = rng.choice(pool)
    return hx(v) if isinstance(v, str) else v


def mailer_addr(rng, ok=.6):
    r = rng.random()
    if r < ok:
        return hx(rng.choice(MAILER_ADDR_OK))
    if r < ok + .25:
        return hx(rng.choice(MAILER_ADDR_BAD))
    if r < ok + .35:
        return hx(rng.choice(MAILER_ADDR_UNICODE))
    return rng.choice([None, 5, True, False, seq([]), hx('A@B.COM')])


def mailer_op(rng, name, final=False):
    """One op: method `name` with random arguments."""
    def a(*vals):
        return {'m': name, 'a': list(vals)}
    if name in ('isHTML',):
        return a(*([rng.choice([True, False, 0, 1, hx(''), hx('0'), None])] if rng.random() < .8 else []))
    if name in ('isSMTP', 'isMail', 'isSendmail', 'isQmail', 'getLastMessageID', 'idnSupported', 'needsSMTPUTF8', 'clearAddresses', 'clearCCs', 'clearBCCs', 'clearReplyTos', 'clearAllRecipients',
                'clearAttachments', 'clearCustomHeaders', 'getCustomHeaders', 'getToAddresses', 'getCcAddresses', 'getBccAddresses', 'getReplyToAddresses', 'getAllRecipientAddresses', 'isError',
                'getTranslations', 'inlineImageExists', 'attachmentExists', 'alternativeExists', 'setMessageType', 'setWordWrap', 'getAttachments'):
        return a()
    if name == 'parseSendmailPath':
        return a(hx(rng.choice(MAILER_SENDMAIL)) if rng.random() < .95 else rng.choice([None, 5, seq([])]))
    if name in ('addAddress', 'addCC', 'addBCC', 'addReplyTo'):
        args = [mailer_addr(rng)]
        if rng.random() < .7:
            args.append(mailer_text(rng, MAILER_NAMES))
        return a(*args)
    if name == 'addOrEnqueueAnAddress':
        return a(hx(rng.choice(['to', 'cc', 'bcc', 'Reply-To', 'x'])), mailer_addr(rng), mailer_text(rng, MAILER_NAMES))
    if name == 'addAnAddress':
        args = [hx(rng.choice(MAILER_KINDS)), mailer_addr(rng)]
        if rng.random() < .7:
            args.append(mailer_text(rng, MAILER_NAMES))
        return a(*args)
    if name == 'setFrom':
        args = [mailer_addr(rng, .7)]
        if rng.random() < .7:
            args.append(mailer_text(rng, MAILER_NAMES))
            if rng.random() < .4:
                args.append(rng.choice([True, False, 0, 1]))
        return a(*args)
    if name == 'validateAddress':
        args = [mailer_addr(rng, .5)]
        if rng.random() < .7:
            args.append(rng.choice([None, hx('php'), hx('html5'), hx('eai'), hx('pcre'), hx('pcre8'), hx('noregex'), hx('PHP'), hx(''), hx('other'), True]))
        return a(*args)
    if name == 'punyencodeAddress':
        return a(hx(rng.choice(MAILER_ADDR_OK + MAILER_ADDR_BAD)))
    if name == 'addressHasUnicodeLocalPart':
        return a(hx(rng.choice(MAILER_ADDR_OK + MAILER_ADDR_UNICODE + ['\u00e4\n@x', 'a\n\u00e4@x', '\u00e4 x', 'abc@\u00e4'])))
    if name == 'anyAddressHasUnicodeLocalPart':
        items = []
        for _ in range(rng.choice([0, 1, 2, 3])):
            addr = hx(rng.choice(MAILER_ADDR_OK + MAILER_ADDR_UNICODE))
            items.append(seq([addr, hx('Name')]) if rng.random() < .4 else addr)
        return a(seq(items))
    if name == 'clearQueuedAddresses':
        return a(hx(rng.choice(['to', 'cc', 'bcc', 'Reply-To', 'x'])))
    if name in ('clearCustomHeader', 'replaceCustomHeader', 'addCustomHeader'):
        args = [mailer_text(rng, MAILER_HEADER_NAMES)]
        if rng.random() < .6:
            args.append(mailer_text(rng, MAILER_HEADER_VALUES))
        return a(*args)
    if name == 'setError':
        return a(hx(rng.choice(['boom', '', 'Oops: x', '0'])))
    if name == 'lang':
        return a(hx(rng.choice(['invalid_address', 'encoding', 'smtp_connect_failed', 'file_access', 'nope', '', 'variable_set', 'Invalid recipient kind', 'invalid_header'])))
    if name == 'setLanguage':
        args = []
        if rng.random() < .9:
            args.append(hx(rng.choice(MAILER_LANGS)))
        return a(*args)
    if name == 'validateEncoding':
        return a(hx(rng.choice(MAILER_ENCODINGS)) if rng.random() < .95 else rng.choice([None, 5, True]))
    if name == 'cidExists':
        return a(mailer_text(rng, MAILER_CIDS))
    if name == 'getBoundary':
        return a(hx(rng.choice(['b1=_x', 'bound', ''])), hx(rng.choice(['', 'utf-8', 'iso-8859-1'])), hx(rng.choice(['', 'text/html', 'text/plain'])), hx(rng.choice(['', '7bit', 'base64', '8bit', 'quoted-printable'])))
    if name == 'endBoundary':
        return a(hx(rng.choice(['b1=_x', 'bound', ''])))
    if name == 'set':
        return a(hx(rng.choice(MAILER_PROPS)), rng.choice([hx('v'), 5, True, None, seq([hx('x')]), hx('')]))
    if name in ('addAttachment', 'addEmbeddedImage'):
        args = [hx(rng.choice(MAILER_PATHS))]
        if name == 'addEmbeddedImage':
            args.append(mailer_text(rng, MAILER_CIDS))
        if rng.random() < .6:
            args.append(hx(rng.choice(['', 'name.txt', 'My File.pdf'])))
            if rng.random() < .6:
                args.append(hx(rng.choice(MAILER_ENCODINGS)))
                if rng.random() < .6:
                    args.append(hx(rng.choice(MAILER_TYPES)))
                    if rng.random() < .6:
                        args.append(hx(rng.choice(MAILER_DISPOSITIONS)))
        return a(*args)
    if name in ('addStringAttachment', 'addStringEmbeddedImage'):
        args = [hx(rng.choice(['data', '', 'bin\x00\xff', 'x' * 20]))]
        if name == 'addStringAttachment':
            args.append(hx(rng.choice(MAILER_FILES)))
        else:
            args.append(mailer_text(rng, MAILER_CIDS))
            args.append(hx(rng.choice(MAILER_FILES)))
        if rng.random() < .6:
            args.append(hx(rng.choice(MAILER_ENCODINGS)))
            if rng.random() < .6:
                args.append(hx(rng.choice(MAILER_TYPES)))
                if rng.random() < .6:
                    args.append(hx(rng.choice(MAILER_DISPOSITIONS)))
        if name == 'addStringEmbeddedImage' and len(args) > 3:
            pass
        return a(*args)
    if name == '__construct':
        return a(*([rng.choice([None, True, False, 1, 0])] if rng.random() < .8 else []))
    if name in ('getLE', 'serverHostname', 'getSMTPXclientAttributes', 'getBoundaries', 'getMailMIME', 'getSentMIMEMessage', 'createHeader', 'getOAuth'):
        return a()
    if name == 'setLE':
        return a(hx(rng.choice(['\r\n', '\n', '\r', '\n\n'])))
    if name == 'fileIsAccessible':
        return a(hx(rng.choice(MAILER_PATHS + [MAILER_FILE, 'phar://x', '/no/such/file'])))
    if name == 'isValidHost':
        return a(rng.choice([hx(x) for x in [
            'localhost', 'example.com', 'a-b.c', '-a.b', 'a-.b', 'a..b', 'a.b.', '.a.b',
            '127.0.0.1', '999.0.0.0', '1.2.3', '[::1]', '[2001:db8::1]', '[::g]', '[]',
            '0', '', 'host name', 'a' * 64 + '.com', 'a' * 260, 'sub.domain-1.example.org',
        ]] + [None, 123, True]))
    if name == 'setSMTPXclientAttribute':
        k = hx(rng.choice(['NAME', 'ADDR', 'PORT', 'PROTO', 'HELO', 'LOGIN', 'DESTADDR', 'DESTPORT', 'BAD', 'name', '']))
        v = rng.choice([hx('val'), hx('127.0.0.1'), hx('25'), None, hx('')])
        return a(k, v)
    if name == 'sign':
        args = [hx(rng.choice(['cert.pem', ''])), hx(rng.choice(['key.pem', ''])), hx(rng.choice(['secret', '']))]
        if rng.random() < .5:
            args.append(hx(rng.choice(['chain.pem', ''])))
        return a(*args)
    if name == 'encodeFile':
        args = [hx(rng.choice(MAILER_PATHS + ['/no/such/file', 'phar://x']))]
        if rng.random() < .7:
            args.append(hx(rng.choice(MAILER_ENCODINGS)))
        return a(*args)
    if name in ('createBody', 'generateId', 'setBoundaries', 'rfcDate'):
        return {'m': name, 'a': [], 'norm': True}
    if name == 'attachAll':
        return a(hx(rng.choice(['attachment', 'inline', ''])), hx(rng.choice(['b1=_fixed', 'bound123'])))
    if name == 'sanitiseDate':
        return a(hx(rng.choice([
            '2020-01-15 12:30:45 UTC', '2023-06-01T08:15:00+02:00', '2022-11-30T23:59:59Z',
            'Mon, 1 Jan 2024 00:00:00 +0000', 'Wed, 15 Jan 2020 12:30:45 -0500',
            '@1700000000', '@0', '2019-03-04', '2021-07-04 00:00:00 +0000',
        ])))
    if name == 'decodeHeader':
        args = [rng.choice([hx(x) for x in [
            '', 'plain text', '=?UTF-8?B?SGVsbG8gV29ybGQ=?=', '=?UTF-8?Q?Hello_World=21?=',
            '=?UTF-8?Q?Caf=C3=A9?= =?UTF-8?Q?_Cr=C3=A8me?=', '=?ISO-8859-1?Q?Caf=E9?=',
            'prefix =?utf-8?q?a_b?= suffix', '=?UTF-8?B?invalid?=', 'no encoding =?broken',
        ]] + [None, 5])]
        if rng.random() < .7:
            args.append(hx(rng.choice(['utf-8', 'iso-8859-1'])))
        return a(*args)
    if name == 'parseEmailString':
        return a(hx(rng.choice([
            '', '  ', 'user@example.com', 'Alice <alice@example.com>', '"Alice Smith" <alice@example.com>',
            "'Bob' <bob@example.com>", '<bare@example.com>', '  Spaced Name  <  s@example.com  > ',
            '"Quoted, Name" <q@example.com>', 'not-an-email',
        ])))
    if name in ('parseSimplerAddresses', 'parseAddresses'):
        s_val = hx(rng.choice([
            '', 'alice@example.com', 'Alice <alice@example.com>, Bob <bob@example.com>',
            '"=?UTF-8?Q?Caf=C3=A9?=" <cafe@example.com>, bad-addr, ok@test.org',
            "'Single' <s@example.com>, <bare@example.com>", 'invalid, also-invalid',
        ]))
        if name == 'parseAddresses':
            args = [s_val]
            if rng.random() < .7:
                args.append(rng.choice([None, False]))
                if rng.random() < .7:
                    args.append(hx(rng.choice(['utf-8', 'iso-8859-1'])))
            return a(*args)
        return a(s_val, hx(rng.choice(['utf-8', 'iso-8859-1'])))
    if name == 'html2text':
        return a(hx(rng.choice([
            '', '<p>Hello &amp; <b>world</b>!</p>', '<head><title>T</title></head><style>p{}</style><script>x()</script><p>Hi &eacute; &#39; &quot; &euro;</p>',
            '   <div>Line 1</div><div>Line 2</div>   ', 'Plain text &lt;3',
        ])), False)
    if name == 'msgHTML':
        html = hx(rng.choice([
            '<p>Hello <b>world</b></p>',
            '<img src="data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw=="><p>Pic</p>',
            '<body background="data:image/png,abc%20def"><p>BG</p></body>',
            '<img src="https://example.com/a.png"><img src="cid:existing"><img src="../secret.png">',
            '<style>body{}</style><script>alert(1)</script>',
        ]))
        args = [html]
        if rng.random() < .5:
            args.append(hx(rng.choice(['', '/no/such/dir'])))
        return a(*args)
    if name == 'doCallback':
        return a(True, seq([]), seq([]), seq([]), hx('Sub'), hx('Body'), hx('a@b.com'), seq([]))
    if name == 'edebug':
        return a(hx(rng.choice(['debug line', '', 'line1\r\nline2'])))
    raise ValueError(name)


MAILER_SETUP = ['addAddress', 'addCC', 'addBCC', 'addReplyTo', 'setFrom', 'addCustomHeader', 'addCustomHeader', 'addStringAttachment', 'addStringEmbeddedImage', 'clearCustomHeader',
                'clearAddresses', 'isHTML', 'addAnAddress']


def mailer_program(rng, function):
    name = function.split('::')[1]
    ops = []
    for _ in range(rng.choice([0, 0, 1, 2, 3, 5, 8])):
        r = rng.random()
        if r < .12:
            ops.append({'prop': rng.choice(['AltBody', 'WordWrap', 'Body', 'CharSet', 'Mailer', 'Sender', 'SMTPDebug']), 'value': rng.choice([hx('alt text'), 40, hx('x'), hx('utf-8'), hx('smtp'), 0])})
            if ops[-1]['prop'] == 'WordWrap' or ops[-1]['prop'] == 'SMTPDebug':
                ops[-1]['value'] = rng.choice([0, 5, 40, 76])
                if ops[-1]['prop'] == 'SMTPDebug':
                    ops[-1]['value'] = 0
            elif ops[-1]['prop'] in ('AltBody', 'Body', 'Sender'):
                ops[-1]['value'] = hx(rng.choice(['alt text', '', '0', 'a long line of words that should wrap at a small column width ok']))
            elif ops[-1]['prop'] == 'CharSet':
                ops[-1]['value'] = hx(rng.choice(['utf-8', 'iso-8859-1', 'us-ascii']))
            else:
                ops[-1]['value'] = hx(rng.choice(['smtp', 'mail', 'sendmail']))
        else:
            ops.append(mailer_op(rng, rng.choice(MAILER_SETUP)))
    if rng.random() < .15 and name not in ('lang', 'setLanguage', 'getTranslations'):
        ops.append(mailer_op(rng, rng.choice(['setMessageType', 'setError', 'addAttachment'])))
    if name in ('createHeader', 'getBoundaries', 'getMailMIME'):
        ops.append({'prop': 'boundary', 'value': {'array': [[1, hx('b1=_fixed01')], [2, hx('b2=_fixed01')], [3, hx('b3=_fixed01')]]}})
    if name in ('createHeader', 'serverHostname'):
        ops.append({'prop': 'Hostname', 'value': hx(rng.choice(['mail.example.com', 'localhost', 'bad host!', '127.0.0.1', '[::1]']))})
    if name == 'createHeader':
        ops.append({'prop': 'MessageDate', 'value': hx(rng.choice(['2020-01-15 12:30:45 UTC', 'Mon, 1 Jan 2024 00:00:00 +0000', '@1700000000', '2023-06-01T08:15:00+02:00']))})
        ops.append({'prop': 'uniqueid', 'value': hx('fixeduid123456')})
        if rng.random() < .5:
            ops.append({'prop': 'Subject', 'value': hx(rng.choice(['Hello', 'Caf\u00e9', 'Subject\r\nInjected', '']))})
        if rng.random() < .4:
            ops.append({'prop': 'MessageID', 'value': hx(rng.choice(['', '<custom@example.com>', 'bad-id']))})
        if rng.random() < .4:
            ops.append({'prop': 'Priority', 'value': rng.choice([None, 1, 3, hx('5')])})
        if rng.random() < .4:
            ops.append({'prop': 'XMailer', 'value': rng.choice([hx(''), hx('CustomMailer 1.0'), hx('   '), False])})
        if rng.random() < .3:
            ops.append({'prop': 'ConfirmReadingTo', 'value': hx(rng.choice(['', 'read@example.com']))})
        if rng.random() < .3:
            ops.append({'prop': 'SingleTo', 'value': rng.choice([True, False])})
        ops.append(mailer_op(rng, 'setMessageType'))
    if name == 'getMailMIME':
        ops.append({'prop': 'Encoding', 'value': hx(rng.choice(['8bit', '7bit', 'base64', 'quoted-printable', 'binary', 'bogus']))})
        ops.append(mailer_op(rng, 'setMessageType'))
    if name == 'getSentMIMEMessage':
        ops.append({'prop': 'MIMEHeader', 'value': hx(rng.choice(['From: a@b.com\r\n', 'X-A: 1   \r\n']))})
        ops.append({'prop': 'mailHeader', 'value': hx(rng.choice(['', 'To: c@d.com\r\n  ']))})
        ops.append({'prop': 'MIMEBody', 'value': hx(rng.choice(['', 'Hello body\r\n']))})
    if name == 'getSMTPXclientAttributes':
        for _ in range(rng.choice([0, 1, 2])):
            ops.append(mailer_op(rng, 'setSMTPXclientAttribute'))
    if name == 'createBody':
        if rng.random() < .7:
            ops = []
        long_line = 'word ' * 220
        ops.append({'prop': 'Body', 'value': hx(rng.choice(['Hello body', '<p>Hi there</p>', 'caf\u00e9 body', '', 'x', 'line1\nline2\r\nline3', long_line, 'tab\tsep']))})
        if rng.random() < .6:
            ops.append({'prop': 'AltBody', 'value': hx(rng.choice(['Plain alt', 'caf\u00e9 alt', long_line, 'alt\nbody']))})
        ops.append({'prop': 'Encoding', 'value': hx(rng.choice(['8bit', '8bit', '8bit', '7bit', '7bit', 'base64', 'quoted-printable', 'binary', 'bogus']))})
        if rng.random() < .3:
            ops.append({'prop': 'Ical', 'value': hx(rng.choice(['BEGIN:VCALENDAR\nMETHOD:PUBLISH\nEND:VCALENDAR', 'BEGIN:VCALENDAR\nmethod:cancel\nEND:VCALENDAR', 'BEGIN:VCALENDAR\nEND:VCALENDAR', '0']))})
        if rng.random() < .25:
            ops.append({'prop': 'UseSMTPUTF8', 'value': rng.choice([True, False])})
        if rng.random() < .2:
            ops.append({'prop': 'CharSet', 'value': hx(rng.choice(['utf-8', 'iso-8859-1', 'us-ascii']))})
        if rng.random() < .2:
            ops.append({'prop': 'WordWrap', 'value': rng.choice([20, 40, 76])})
        if rng.random() < .15:
            ops.append({'prop': 'Mailer', 'value': hx(rng.choice(['smtp', 'sendmail', 'mail']))})
        for _ in range(rng.choice([0, 0, 1, 2, 3])):
            ops.append(mailer_op(rng, rng.choice(['addStringAttachment', 'addStringEmbeddedImage', 'addStringAttachment', 'addStringAttachment', 'addAttachment'])))
        ops.append(mailer_op(rng, 'setMessageType'))
    if name == 'attachAll':
        ops.append(mailer_op(rng, 'addStringAttachment'))
        if rng.random() < .5:
            ops.append(mailer_op(rng, 'addStringEmbeddedImage'))
    ops.append(mailer_op(rng, name, True))
    if name == 'setLE':
        ops.append(mailer_op(rng, 'getLE'))
    if rng.random() < .25:
        ops.append(mailer_op(rng, rng.choice(['getToAddresses', 'getAttachments', 'getCustomHeaders', 'isError'])))
    exceptions = rng.choice([None, None, True, True, False, 1, 0])
    return {'mailer': {'exceptions': exceptions, 'ops': ops}}


MAIL_DSNS = ['smtp://user:pass@smtp.example.com:587', 'smtps://smtp.example.com', 'smtps://u:p@host:2525?SMTPAutoTLS=0', 'mail://localhost', 'sendmail://localhost', 'qmail://x',
             'smtp://host?CharSet=utf-8&WordWrap=70&Priority=1&SMTPDebug=2', 'smtp://host?Unknown=1', 'smtp://host?Mailer=x', 'ftp://host', 'smtp:/nohost', 'nohost', '',
             'smtp://host:99999999', 'smtp://:pass@host', 'smtp://user@host', 'smtp://host?AllowEmpty=true&SingleTo=0&do_verp=1', 'smtp://host?a[]=1',
             'smtp://host?SMTPOptions[ssl][verify_peer]=0', 'smtp://host?Subject=a%20b&XMailer=', 'smtp://host?CustomHeader=x', 'smtp://host?0=1', 'smtp://host?',
             'smtp://host?WordWrap[]=1', 'sendmail://h?Sender=x', 'smtp://user:p%40ss@h:25/path?x', '//host', 'smtp://[::1]:25', 'SMTP://host', 'smtp://host#frag', 'mail://u@h',
             'smtp://h?Priority=abc', 'smtp://h?SMTPDebug=3x', 'smtp://h?Hostname=x&Port=1&Username=u&Password=p&ErrorInfo=e&SMTPAuth=1', 'smtp://h?ContentType=text/html&Encoding=base64',
             'smtp://h?UseSendmailOptions=0&DKIM_copyHeaderFields=false&SMTPKeepAlive=yes', 'smtp://h?exceptions=1', 'smtp://h?Priority[]=5', 'smtp://h?SMTPSecure=ssl&SMTPAutoTLS=',
             'smtp://h?CharSet=%C3%A9', 'smtp://h?a=1&a=2', 'smtp://h?%53%75bject=x', 'smtp://h?Sub ject=x', 'smtp://h?WordWrap=-5', 'smtp://h?Priority=9999999999999999999',
             'mail://h?Mailer=smtp', 'x://h', 'smtp://h:0', 'smtp://h:65535', 'smtps://h:25', 'smtps://u@h', 'smtps://h?SMTPDebug=1', ' smtp://h', 'smtp://h ', 'smtp:///x', 'smtp://h?XMailer=%20', 'smtp://h?CharSet=utf-8', 'smtp://h?WordWrap=50&Subject=Hi', 'smtp://h?SMTPAutoTLS=0&do_verp=1', 'smtp://u:p@h:587?SMTPSecure=tls&Timeout=30', 'smtps://h?Encoding=base64&XMailer=Mine',
             'smtp://h?Priority=3', 'smtp://h?AllowEmpty=1&SingleTo=1', 'sendmail://h?CharSet=iso-8859-1', 'mail://h?WordWrap=76', 'smtp://h?Host=other&AuthType=LOGIN&Helo=me.example']
MAIL_OPTION_KEYS = ['CharSet', 'WordWrap', 'Priority', 'SMTPDebug', 'AllowEmpty', 'SingleTo', 'Subject', 'XMailer', 'Hostname', 'Mailer', 'Port', 'Nope', 'Body', 'SMTPSecure', 'do_verp',
                    'UseSendmailOptions', 'DKIM_copyHeaderFields', 'SMTPKeepAlive', 'SMTPAutoTLS', 'ContentType', 'smtp', 'exceptions', 'ErrorInfo', 'Username']
MAIL_OPTION_KEYS_OK = ['CharSet', 'WordWrap', 'Priority', 'SMTPDebug', 'AllowEmpty', 'SingleTo', 'Subject', 'XMailer', 'Body', 'SMTPSecure', 'do_verp', 'UseSendmailOptions',
                       'DKIM_copyHeaderFields', 'SMTPKeepAlive', 'SMTPAutoTLS', 'ContentType', 'Encoding', 'Host', 'Timeout', 'AuthType', 'Helo', 'Sender', 'From', 'Debugoutput']
MAIL_OPTION_VALUES = ['1', '0', '', 'abc', '70', 'false', 'true', 'x y', '5x', '-3', '1e2', ' 7']


def mail_extra_program(rng, function):
    name = function.split('::')[1]
    if '\\POP3::' in function:
        return pop3_program(rng, name)
    if name == 'errorMessage':
        pool = ['plain', '<b>bold</b> & "quoted" \'single\'', '', 'caf\u00e9 \u20ac', 'a&amp;b', 'tab\there\nnewline', '0']
        if rng.random() < .25:
            return {'mailexc': hx(bytes(rng.choice([0x41, 0xff, 0xc3, 0x28, 0x80, 0xe2, 0x82, 0xac, 0x3c, 0x26]) for _ in range(rng.randint(1, 8))))}
        return {'mailexc': hx(rng.choice(pool))}
    exceptions = rng.choice([None, None, True, False, 1, 0])
    mailer = {'mailer_obj': 1}
    dsn = hx(rng.choice(MAIL_DSNS)) if rng.random() < .96 else rng.choice([None, 5, True, seq([])])
    if name == 'mailer':
        args = [dsn] + ([rng.choice([None, True, False, 1, 0])] if rng.random() < .5 else [])
    elif name == 'configure':
        args = [mailer, dsn]
    elif name in ('parseDSN', 'parseUrl'):
        args = [dsn]
    else:
        def config():
            pairs = []
            if rng.random() < .93:
                pairs.append(('scheme', hx(rng.choice(['smtp', 'smtps', 'mail', 'sendmail', 'qmail', 'ftp', '', '0', 'SMTP']))))
            if rng.random() < .9:
                pairs.append(('host', hx(rng.choice(['h.example.com', 'localhost', '', '0']))))
            if rng.random() < .4:
                pairs.append(('port', rng.choice([25, 465, 587, 0, 99999])))
            if rng.random() < .4:
                pairs.append(('user', hx(rng.choice(['u', '', '0', 'me@x']))))
            if rng.random() < .4:
                pairs.append(('pass', hx(rng.choice(['p', '', '0', 'secret']))))
            if rng.random() < .4:
                pairs.append(('query', options()))
            return arr(pairs)

        def options():
            pairs = []
            for _ in range(rng.choice([0, 1, 2, 3])):
                key = rng.choice(MAIL_OPTION_KEYS_OK) if rng.random() < .75 else (rng.choice(MAIL_OPTION_KEYS) if rng.random() < .85 else rng.choice([0, 1]))
                value = hx(rng.choice(MAIL_OPTION_VALUES)) if rng.random() < .85 else rng.choice([seq([hx('1')]), seq([]), None, True])
                pairs.append((key, value))
            return arr(pairs)
        if name == 'configureOptions':
            args = [mailer, options()]
        else:
            args = [mailer, config()]
    return {'dsn': {'m': name, 'exceptions': exceptions, 'args': args}}


POP3_TEXTS = ['+OK POP3 ready', '-ERR bad', '', '+OK', '+OKAY', ' +OK', 'ok', 'x+OK', '+ok', "+OK\r\n", 'Err: <x>', '0', 'caf\u00e9']


def pop3_program(rng, name):
    ops = []
    for _ in range(rng.choice([0, 0, 1, 2, 3, 5])):
        r = rng.random()
        if r < .5:
            ops.append({'m': 'checkResponse', 'a': [hx(rng.choice(POP3_TEXTS))]})
        elif r < .8:
            ops.append({'m': 'setError', 'a': [rng.choice([hx('boom'), hx(''), 5, None, True, seq([hx('x')])])]})
        else:
            ops.append({'m': 'catchWarning', 'a': [rng.choice([2, 8, 0, hx('x')]), hx(rng.choice(['fsockopen(): failed', '', 'a;b'])), hx('/p/f.php'), rng.choice([1, 99, 0])]})
    if name == 'setError':
        a = [rng.choice([hx('boom'), hx(''), hx('Not connected to POP3 server'), 5, 1.5, None, True, False, seq([hx('x')]), seq([])])]
    elif name == 'getErrors':
        a = []
    elif name == 'checkResponse':
        a = [hx(rng.choice(POP3_TEXTS)) if rng.random() < .93 else rng.choice([None, 5, True, seq([])])]
    elif name == 'catchWarning':
        a = [rng.choice([2, 8, 0, 256, hx('2'), None]), rng.choice([hx('fsockopen(): Unable'), hx(''), hx('a b'), 5, None]), rng.choice([hx('/p/f.php'), hx(''), None]), rng.choice([1, 99, 0, hx('7'), None])]
    else:
        text = rng.choice(['plain', 'a\x00b\x1fc\x7fd', '', 'caf\u00e9\n\t', '\r\n', 'x\x7f', '\x01\x02'])
        if rng.random() < .2:
            a = [hx(bytes(rng.choice([0x41, 0x00, 0xff, 0xc3, 0x28, 0x1f, 0x7f]) for _ in range(rng.randint(0, 6))))]
        elif rng.random() < .1:
            a = [rng.choice([None, 5, True, seq([])])]
        else:
            a = [hx(text)]
    ops.append({'m': name, 'a': a})
    if rng.random() < .4:
        ops.append({'m': 'getErrors', 'a': []})
    return {'pop3': ops}


def id3_key(rng, extra=()):
    r = rng.random()
    if r < .6:
        return rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 29, 30, 31, 32, 63, 147, 148, 255, 256, -1, 1000] + list(extra))
    if r < .8:
        return hx(rng.choice(['0', '1', '2', '3', '03', '7', '12', 'abc', '', ' 1', '1 ', '1.5', '1e1', '0x1', '-1', 'RX', 'CR', 'rx'] + [str(e) for e in extra[:2]]))
    if r < .93:
        return rng.choice([1.5, 2.0, 0.0, -0.5, 1e3, True, False, None])
    return rng.choice([seq([]), seq([1])])


def getid3_module_program(rng, function):
    name = function.split('::')[1]
    flac_ids = [0x41544348, 0x42534F4C, 0x7065656D, 0x786D6364, 0x72696666, 0, 0x41544349]
    if name == 'serviceTypeLookup':
        return {'args': [id3_key(rng), id3_key(rng)]}
    if name == 'channelsEnabledLookup':
        return {'args': [rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, -1, 1.5, hx('3'), hx('0'), hx('7'), None, True, False, hx('x')]), rng.choice([0, 1, True, False, None, hx('x'), 5])]}
    if name == 'heavyCompression':
        return {'args': [rng.choice([0, 1, 15, 16, 0x80, 0xF0, 0xFF, 0x7F, 0x100, -1, -128, rng.getrandbits(8), rng.getrandbits(8), rng.getrandbits(12), 3.7, hx('200'), hx('0x10'), None, True, False])]}
    if name == 'frameSizeLookup':
        return {'args': [rng.choice([rng.randrange(0, 80), rng.randrange(0, 40), -1, 255, hx('5'), 3.5, None, True]), rng.choice([0, 1, 2, 3, 4, hx('1'), hx('2'), True, False, None, 1.0, -1])]}
    if name == 'bitrateLookup' and function.startswith('getid3_ac3'):
        return {'args': [rng.choice([rng.randrange(0, 80), rng.randrange(0, 40), -1, 255, hx('5'), 3.5, None, True])]}
    if name == 'dialogNormalization':
        return {'args': [rng.choice([0, 1, 15, 31, -5, 100, 2**62, -2**62, 1.5, hx('7'), hx(' 3'), hx('3 '), hx('1e1'), None, True, False]),
                         rng.choice([6, 7, 5, 8, 0, hx('7'), hx('6'), 7.0, 6.0, True, False, None, hx('x'), -7])]}
    if name == 'numChannelsLookup':
        return {'args': [id3_key(rng)]}
    if name == 'OggPageSegmentLength':
        table = [rng.choice([0, 1, 100, 254, 255, 255, 255, 7, 255]) for _ in range(rng.choice([0, 1, 2, 3, 5, 8]))]
        info = arr([('segment_table', seq(table))]) if rng.random() < .93 else rng.choice([arr([]), seq([]), None, arr([('segment_table', None)]), arr([('segment_table', hx('x'))])])
        args = [info]
        if rng.random() < .8:
            args.append(rng.choice([0, 1, 2, 3, 4, -1, 10, hx('2'), 2.0, None, True]))
        return {'args': args}
    if name == 'get_quality_from_nominal_bitrate':
        return {'args': [rng.choice([0, 1000, 32000, 64000, 96000, 112000, 127999, 128000, 160000, 192000, 255999, 256000, 288000, 319999, 320000, 500000, 700000, -64000, 1500, 12345678,
                                      128000.5, hx('160000'), hx('1e5'), None, True, rng.randrange(0, 600000)])]}
    if name == 'cutfield':
        pool = ['plain', '  padded  ', 'nul\x00after', '\x00', '', 'a\x00b\x00c', ' \t\n\x0b x \x00', 'café', '0', '  0  ', '\x00 lead']
        return {'args': [hx(rng.choice(pool)) if rng.random() < .93 else rng.choice([None, 5, 1.5, True, seq([hx('a')])])]}
    if name == 'ArrayOfGenres':
        return {'args': [] if rng.random() < .3 else [rng.choice([True, False, 1, 0, None, hx(''), hx('0'), hx('a')])]}
    if name == 'LookupGenreName':
        args = [id3_key(rng, [17, 79, 80, 191, 192, 240, 255]) if rng.random() < .85 else hx(rng.choice(['RX', 'CR']))]
        if rng.random() < .6:
            args.append(rng.choice([True, False, 1, 0, None]))
        return {'args': args}
    if name in ('LookupGenreID', 'StandardiseID3v1GenreName'):
        names = ['Blues', 'blues', 'Classic Rock', 'classicrock', 'CLASSIC  ROCK', 'Hip-Hop', 'hiphop', 'Cover', 'Remix', 'Unknown', 'Psybient', 'Japanese Sky', 'Irish & Scottish',
                 'nonexistent genre', '', ' ', '0', '5', 'Rock', 'Pop', 'POP', 'Drum & Bass', "Children's Song", 'Neue Deutsche Welle']
        arg = hx(rng.choice(names)) if rng.random() < .92 else rng.choice([None, 5, 1.5, True, False, seq([hx('x')])])
        args = [arg]
        if name == 'LookupGenreID' and rng.random() < .5:
            args.append(rng.choice([True, False, 1, 0, None]))
        return {'args': args}
    if name == 'GenerateID3v1Tag':
        def txt(n):
            return hx(rng.choice(['', 'Title', 'A long title that is certainly longer than thirty bytes', '  spaced  ', 'café café café café café café', 'nul\x00x', '0', 'x' * n]))
        track = rng.choice(['', '', 0, 1, 5, 255, 256, -1, hx('7'), hx('0'), hx('300'), hx(''), 5.5, None, True, False, hx('3x')])
        genre = rng.choice([0, 1, 12, 147, 148, 255, -1, 300, hx('17'), hx('abc'), hx(''), 5.5, None, True, False, hx('200')])
        year = rng.choice([hx('2024'), hx('99'), hx('12345'), hx(''), 2024, 99, None, hx(' 24 ')])
        args = [txt(30), txt(30), txt(30), year, genre, txt(30)]
        if rng.random() < .7:
            args.append(track)
        return {'args': args}
    # plain key lookups
    extra = flac_ids if name == 'applicationIDLookup' else []
    return {'args': [id3_key(rng, extra)]}


def getid3_module_program2(rng, function):
    name = function.split('::')[1]
    cls = function.split('::')[0]
    scalar = lambda: rng.choice([0, 1, 2, 3, 4, 5, 15, 16, 255, -1, hx(''), hx('1'), 1.5, None, True, False])
    if name == 'parseSTREAMINFOdata':
        raw = bytes(rng.getrandbits(8) for _ in range(rng.choice([34, 34, 34, 20, 10, 0, 40])))
        if rng.random() < .3:
            raw = bytes([0x10, 0, 0x10, 0, 0, 0, 0, 0, 0, 0]) + bytes([0x0a, 0xc4, 0x42, 0xf0, 0, 0x01, 0x51, 0x80]) + raw[18:]
        return {'args': [hx(raw) if rng.random() < .95 else rng.choice([None, 5])]}
    if name.startswith('LookupExtendedHeaderRestrictions'):
        return {'gid3': True, 'args': [rng.choice([0, 1, 2, 3, 4, -1, 255, hx('1'), hx('x'), 1.5, None, True, False])]}
    if name in ('LookupCurrencyUnits', 'LookupCurrencyCountry'):
        return {'gid3': True, 'args': [hx(rng.choice(['USD', 'EUR', 'GBP', 'JPY', 'AUD', 'ZZZ', '', 'usd', 'AED', 'ZWD', 'YER', 'CHF', 'xyz'])) if rng.random() < .94 else rng.choice([None, 5, True])]}
    if cls == 'getid3_id3v2':
        if name == 'LanguageLookup':
            codes = ['eng', 'ENG', 'xxx', 'XXX', 'deu', 'fre', 'zho', 'abc', '', 'e', 'engl', 'Afar', 'aar', 'zul', 'tlh', 'mis', 'und']
            return {'args': [hx(rng.choice(codes))] + ([rng.choice([True, False, 1, 0])] if rng.random() < .4 else [])} if rng.random() < .9 else {'args': [rng.choice([5, None, True, 1.5])]}
        if name in ('FrameNameLongLookup', 'FrameNameShortLookup'):
            frames = ['APIC', 'TIT2', 'TPE1', 'COMM', 'USLT', 'rgad', 'TFEA', 'TSTU', 'COM', 'WXX', 'WXXX', 'ZZZZ', '', 'apic', 'TALB', 'PRIV', 'CHAP', 'TXXX', 'UFID', 'A', 'RVA2', 'XXX']
            return {'args': [hx(rng.choice(frames)) if rng.random() < .93 else rng.choice([None, 5, True, 1.5])]}
        if name == 'RemoveStringTerminator':
            strings = ['abc\x00', 'abc', '', '\x00', 'a\x00\x00', 'abc\x00\x00', 'x', '0', 'abcd']
            terms = ['\x00', '\x00\x00', '', 'c', 'bc', 'abcd', 'abcde', '0']
            return {'args': [hx(rng.choice(strings)), hx(rng.choice(terms))]}
        if name == 'MakeUTF16emptyStringEmpty':
            return {'args': [rng.choice([hx('\x00'), hx('\x00\x00'), hx(b'\xff\xfe'), hx(b'\xfe\xff'), hx(''), hx('a'), hx('0'), hx(' '), 0, None, True, False, 1.5, hx('\x00\x00\x00')])]}
        if name == 'IsValidID3v2FrameName':
            frames = ['TIT2', 'TIT', 'tit2', 'T1T2', '1IT2', 'TI', '', 'XTIT2X', 'ab', 'AB', 'ABC', 'ABCD', 'A1B2', 'a\nABC', 'TÄT2']
            return {'args': [hx(rng.choice(frames)), rng.choice([2, 3, 4, 5, 0, hx('2'), hx('3'), 2.0, True, None, hx('x')])]}
        if name == 'IsANumber':
            nums = ['0', '12', '-5', '1.5', '-1.5', '.5', '5.', '', '1e3', ' 1', '1 ', '12\n', '1.5\n', '--1', '+1', '007', '1.2.3', 'abc', '-']
            args = [hx(rng.choice(nums)) if rng.random() < .94 else rng.choice([5, 1.5, None, True])]
            if rng.random() < .8:
                args.append(rng.choice([True, False, 1, 0]))
                if rng.random() < .8:
                    args.append(rng.choice([True, False, 1, 0]))
            return {'args': args}
        if name == 'IsValidDateStampString':
            dates = ['20240115', '19991231', '20240230', '20240231', '20240431', '20241301', '20240001', '20240100', '00000000', '30240115', '2024011', '202401155', '20240115\n', '2024-01-15',
                     '20240229', '20240332', '20240631', '20241131', '20240930', 'abcdefgh', '', '11111111', '29990909', '20001010']
            return {'args': [hx(rng.choice(dates)) if rng.random() < .94 else rng.choice([20240115, None, True, 1.5])]}
        if name == 'ID3v2HeaderLength':
            return {'args': [rng.choice([2, 3, 4, 5, 0, hx('2'), hx('3'), 2.0, True, None, hx('x'), -2])]}
        if name == 'ID3v22iTunesBrokenFrameName':
            names = ['BUF ', 'CNT\x00', 'COM ', 'TT2 ', 'TYE\x00', 'WXX ', 'XXX ', 'BUFF', 'BUF', 'TIT2', 'TAL ', '    ', '123 ', 'PIC\x00', '', 'ULT ', 'bUF ', 'WCP\x00']
            return {'args': [hx(rng.choice(names)) if rng.random() < .94 else rng.choice([None, 5, True])]}
        if name == 'APICPictureTypeLookup':
            args = [rng.choice([0, 3, 20, 21, -1, hx('3'), None, True, 1.5, hx('x')])]
            if rng.random() < .4:
                args.append(rng.choice([True, False, 1, 0]))
            return {'args': args}
        if name == 'ETCOEventLookup':
            return {'args': [rng.choice([0, 1, 0x16, 0x17, 0x18, 0xDF, 0xE0, 0xEF, 0xF0, 0xFC, 0xFD, 0xFE, 0xFF, 0x100, -1, hx('23'), hx('224'), hx('abc'), 22.5, 0xDF + 0.5, None, True, False, hx('')])]}
        return {'args': [rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 255, -1, hx('2'), hx(''), 1.5, None, True, False])]}
    if cls == 'getid3_mp3':
        if name == 'MPEGaudioHeaderDecode':
            raw = rng.choice([bytes([0xFF, 0xFB, 0x90, 0x00]), bytes([0xFF, 0xFA, 0x92, 0x44]), bytes([0xFF, 0xE3, 0x18, 0xC4]), bytes([0xFF, 0xF3, 0xA0, 0x0F]), bytes(rng.getrandbits(8) for _ in range(4)),
                              bytes(rng.getrandbits(8) for _ in range(rng.choice([0, 1, 3, 4, 5]))), b'\xff\xfb\x90'])
            return {'args': [hx(raw)] if rng.random() < .95 else [rng.choice([None, 5, True])]}
        if name == 'MPEGaudioHeaderBytesValid':
            raw = rng.choice([bytes([0xFF, 0xFB, 0x90, 0x00]), bytes([0xFF, 0xFA, 0x92, 0x44]), bytes([0xFF, 0xE3, 0x18, 0xC4]), bytes([0xFF, 0xFB, 0xF0, 0x00]), bytes([0xFF, 0xF3, 0xA0, 0x0F]),
                              bytes([0xFF, 0xFB, 0x90, 0x00]), bytes(rng.getrandbits(8) for _ in range(4)), bytes([0xFF, 0xEB, 0x00, 0x00]), b'\xff\xfb'])
            args = [hx(raw)]
            if rng.random() < .5:
                args.append(rng.choice([True, False]))
            return {'args': args}
        if name == 'MPEGaudioHeaderValid':
            def num(lo, hi):
                return rng.choice([rng.randrange(lo, hi + 1), rng.randrange(lo, hi + 1), -1, hx(str(rng.randrange(lo, hi + 1))), None, 1.5])
            pairs = [('synch', rng.choice([0x0FFE, 0x0FFF, 0x0FFF, 0x0FFE | 0x1000, 0, 0x0FFC, 0xFFE, None, hx('4094')])),
                     ('version', num(0, 4)), ('layer', num(0, 4)), ('bitrate', num(0, 16)), ('sample_rate', num(0, 3)), ('channelmode', num(0, 4)), ('modeextension', num(0, 4)),
                     ('emphasis', num(0, 4))]
            if rng.random() < .85:
                pairs = [(k, (v if k != 'synch' else 0x0FFF)) for k, v in pairs]
            if rng.random() < .6:
                good = {'synch': rng.choice([0x0FFF, 0x0FFE]), 'version': rng.choice([0, 2, 3]), 'layer': rng.choice([1, 2, 3]), 'bitrate': rng.choice([1, 5, 9, 14, 14, 15, 0]),
                        'sample_rate': rng.choice([0, 1, 2]), 'channelmode': rng.choice([0, 1, 2, 3]), 'modeextension': rng.choice([0, 1, 2, 3]), 'emphasis': rng.choice([0, 1, 3])}
                pairs = [(k, good[k]) for k, _ in pairs]
                if rng.random() < .3:
                    k = rng.choice(list(good))
                    pairs = [(kk, (rng.choice([-1, 4, 7, 15, None]) if kk == k else vv)) for kk, vv in pairs]
            if rng.random() < .1:
                pairs = pairs[:rng.randrange(len(pairs))]
            args = [arr(pairs) if rng.random() < .96 else rng.choice([None, 5, hx('x'), seq([])])]
            if rng.random() < .5:
                args.append(False)
                if rng.random() < .7:
                    args.append(rng.choice([True, False]))
            return {'args': args}
        if name == 'MPEGaudioFrameLength':
            bitrate = rng.choice([32000, 64000, 128000, 192000, 320000, 8000, 0, -1, hx('free'), hx('128000'), 448000, 160000])
            version = rng.choice([hx('1'), hx('2'), hx('2.5'), 1, 2, hx('x'), 1.0])
            layer = rng.choice([1, 2, 3, hx('1'), hx('2'), hx('3'), 0, hx('x')])
            return {'args': [bitrate, version, layer, rng.choice([0, 1, True, False, None]), rng.choice([44100, 48000, 32000, 22050, 24000, 16000, 11025, 8000, 0, -1, hx('44100')])]}
        if name == 'ClosestStandardMP3Bitrate':
            return {'args': [rng.choice([0, 1000, 8000, 7999, 8500, 31999, 33000, 40000, 44100, 48000, 50000, 64000, 100000, 127999, 128000, 129000, 190000, 250000, 300000, 319000, 320000, 321000, 400000, 500000,
                                          1000000, 12345, 128000.5, 96123.7, hx('160000'), rng.randrange(0, 600000), rng.randrange(0, 400000) + rng.random()])]}
        if name == 'XingVBRidOffset':
            return {'args': [rng.choice([hx('1'), hx('2'), hx('2.5'), 1, 2, 2.5, hx('3'), None, True, hx('x')]), rng.choice([hx('mono'), hx('stereo'), hx('joint stereo'), hx('dual channel'), hx('x'), 0, None])]}
        if name == 'LAMEpresetUsedLookup':
            def tag():
                pid = rng.choice([0, 8, 100, 128, 319, 320, 321, 410, 420, 430, 440, 450, 460, 470, 480, 490, 500, 1000, 1001, 1005, 1007, 1010, 1015, 1008, 999, 5, 9999, -1, hx('450'), hx('abc'), hx(''), None, 1.5, True])
                vm = rng.choice([hx('cbr'), hx('abr'), hx('vbr-old / vbr-rh'), hx(''), 0, 3, None, True, hx('CBR')])
                raw = rng.choice([4, 3, 0, hx('4'), None, 4.0])
                pairs = [('preset_used_id', pid), ('vbr_method', vm), ('raw', arr([('vbr_method', raw)]))]
                if rng.random() < .1:
                    pairs = pairs[:2]
                return arr(pairs)
            return {'args': [tag() if rng.random() < .95 else rng.choice([None, 5, hx('x'), seq([])])]}
        if name.endswith('Array'):
            return {'args': []}
        return {'args': [rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 255, -1, hx('2'), hx(''), 1.5, None, True, False])]}
    if cls == 'getid3_matroska':
        return {'args': [rng.choice([10, 20, 30, 40, 50, 60, 70, 0, 1, 2, 3, 4, 100, -1, hx('A_AAC'), hx('A_AC3'), hx('V_MPEG4/ISO/AVC'), hx('V_VP9'), hx('S_TEXT/UTF8'), hx('x'), hx(''), hx('10'), 1.5, None, True,
                                  hx('A_MPEG/L3'), hx('A_PCM/INT/LIT')])]}

    if cls == 'getid3_quicktime':
        if name == 'QuicktimeLanguageLookup':
            return {'gid3': True, 'args': [rng.choice([0, 1, 5, 10, 32, 138, 139, 140, 1000, 5000, 10000, 15000, 20000, 32766, 32767, 32768, -1, 0x6e65, 0x15c7, 0x4a2a, 0x2b6a, hx('5'), hx('x'), 1.5, None, True, rng.randrange(0, 33000)])]}
        if name in ('QuicktimeVideoCodecLookup', 'QuicktimeAudioCodecLookup', 'QuicktimeDCOMLookup'):
            codes = ['avc1', 'mp4v', 'jpeg', 'zlib', 'adec', 'mp4a', 'aac ', 'alac', '.mp3', 'ima4', 'nope', '', 'WRLE', 'yuv2', 'SVQ3', 'rpza', 'twos', 'sowt']
            return {'gid3': True, 'args': [hx(rng.choice(codes)) if rng.random() < .94 else rng.choice([None, 5, True])]}
        return {'gid3': True, 'args': [rng.choice([0, 1, 2, 4, 5, 6, 8, 9, 10, 11, 14, 16, 21, 24, 32, 33, 34, 36, 40, 143460, 143445, 143441, 143555, 0x0F, 0x20, 0x40, 0xFF, 0xFE, 100, -1, hx('2'), hx(''), 1.5, None, True])]}
    if cls == 'getid3_asf':
        if name in ('KnownGUIDs',):
            return {'args': []}
        if name == 'GUIDname':
            guids = ['14E6A5CB-C672-4332-8399-A96952065B5A', '75B22630-668E-11CF-A6D9-00AA0062CE6C', '8CABDCA1-A947-11CF-8EE4-00C00C205365', 'nope', '', '75b22630-668e-11cf-a6d9-00aa0062ce6c',
                     'B7DC0791-A9B7-11CF-8EE6-00C00C205365', '0', 'F8699E40-5B4D-11CF-A8FD-00805F5C442B']
            return {'args': [hx(rng.choice(guids)) if rng.random() < .93 else rng.choice([None, 0, 5, True, 1.5])]}
        if name == 'GUIDtoBytestring':
            guids = ['75B22630-668E-11CF-A6D9-00AA0062CE6C', '14E6A5CB-C672-4332-8399-A96952065B5A', 'ffffffff-ffff-ffff-ffff-ffffffffffff', '00000000-0000-0000-0000-000000000000', '', 'short',
                     '75B22630668E11CFA6D900AA0062CE6C', 'ZZZZZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZZZZZZZZZ', '12345678-1234-1234-1234-1234567890AB', '75B22630-668E-11CF-A6D9-00AA0062CE6C-extra']
            return {'args': [hx(rng.choice(guids)) if rng.random() < .94 else rng.choice([None, 5, True])]}
        if name == 'BytestringToGUID':
            raw = bytes(rng.getrandbits(8) for _ in range(rng.choice([16, 16, 16, 0, 1, 8, 15, 17, 20])))
            return {'args': [hx(raw) if rng.random() < .94 else rng.choice([None, 5, True])]}
        if name == 'FILETIMEtoUNIXtime':
            ft = rng.choice([116444736000000000, 116444736000000001, 116444736005000000, 133000000000000000, 0, 116444735999999999, 129000000000000000, 2**62, 1.33e17, hx('133000000000000000'),
                             hx('abc'), None, True, -5, 132999999999999999, 116444736000000000 + 5000000, 116444736000000000 + 15000000, 116444736000000000 + 25000000])
            args = [ft]
            if rng.random() < .6:
                args.append(rng.choice([True, False, 1, 0]))
            return {'args': args}
        if name == 'TrimTerm':
            return {'args': [hx(rng.choice(['abc\x00\x00', 'abc', '', '\x00\x00', '\x00', 'a\x00b\x00', 'x\x00\x00\x00\x00', 'ab\x00', b'a\x00\x00\x00'.decode('latin-1')]))]}
        return {'args': [rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 0xFFFF, 0x10, 255, -1, hx('1'), hx(''), 1.5, None, True, False])]}
    if cls == 'getid3_riff':
        if name == 'parseWAVEFORMATex':
            raw = bytes(rng.getrandbits(8) for _ in range(rng.choice([16, 18, 16, 20, 14, 2, 0, 17, 30])))
            if rng.random() < .4:
                raw = bytes([rng.choice([1, 2, 3, 0x11, 0x55, 0x161, 0xFFFE, 0xFFFF, 7, 0] ) & 0xff, rng.choice([0, 1, 2])]) + raw[2:]
            return {'args': [hx(raw) if rng.random() < .96 else rng.choice([None, 5, True])]}
        if name == 'ParseBITMAPINFOHEADER':
            raw = bytes(rng.getrandbits(8) for _ in range(rng.choice([40, 40, 40, 36, 20, 0, 44, 16])))
            args = [hx(raw) if rng.random() < .96 else rng.choice([None, 5, True])]
            if rng.random() < .6:
                args.append(rng.choice([True, False, 1, 0, None, hx('0')]))
            return {'args': args}
        if name == 'ParseDIVXTAG':
            def tag():
                parts = [rng.choice(['Title', '  padded  ', '', 'T' * 40]).ljust(32, ' ')[:32], rng.choice(['Artist', '', 'A' * 30]).ljust(28, '\x00')[:28],
                         rng.choice(['2024', '99', '', 'abcd', '0000', ' 12 ']).ljust(4, ' ')[:4], rng.choice(['A comment', '', 'C' * 60]).ljust(48, ' ')[:48],
                         rng.choice(['0', '7', '21', '22', '255', '', 'abc', ' 3']).ljust(3, ' ')[:3]]
                return ''.join(parts).encode('latin-1') + bytes([rng.choice([0, 1, 3, 5, 6, 200])])
            raw = tag() if rng.random() < .92 else bytes(rng.getrandbits(8) for _ in range(rng.choice([0, 10, 100, 116, 130])))
            args = [hx(raw) if rng.random() < .97 else rng.choice([None, 5])]
            if rng.random() < .6:
                args.append(rng.choice([True, False, 1, 0]))
            return {'args': args}
        if name == 'parseComments':
            keys = ['IART', 'INAM', 'ICMT', 'IGNR', '____', 'IXXX', 'ISFT', 'ICRD']
            info = []
            for k in rng.sample(keys, rng.randint(0, 5)):
                entries = [(rng.choice([0, 1, 'a']), arr([('data', hx(rng.choice(['Song', '  padded  ', '', '0', ' ', 'café', 'x\x00y'])))]) if rng.random() < .9 else arr([('size', 3)])) for _ in range(rng.randint(0, 3))]
                info.append((k, arr(entries)))
            target = []
            for k in rng.sample(['artist', 'title', 'comment', 'genre', 'other'], rng.randint(0, 3)):
                target.append((k, seq([hx('old')]) if rng.random() < .8 else seq([])))
            return {'byref': {'args': [arr(info) if rng.random() < .96 else rng.choice([None, 5, hx('x'), seq([])]), arr(target) if rng.random() < .95 else None]}}
        if name == 'wFormatTagLookup':
            return {'args': [rng.choice([0, 1, 2, 3, 6, 7, 0x11, 0x55, 0x161, 0x2000, 0xFFFE, 0xFFFF, 0x10000, -1, 0x1234, 85, rng.randrange(0, 0x20000), 1.0, True, None])]}
        if name == 'fourccLookup':
            return {'args': [hx(rng.choice(['MJPG', 'DIVX', 'XVID', 'H264', 'avc1', 'swot', '____', 'ZPEG', 'YV12', 'cvid', 'mp4v', 'MSVC', 'nope', '', 'DIV', 'Mjpg', 'ébcd', 'WMV1', 'VP80'])) if rng.random() < .94 else rng.choice([None, 5, True])]}
        return {'args': [hx(rng.choice(['©kwd', '©BPM', '©trt', 'kwd', 'nope', '', '©ZZZ', '©des', '©alb'])) if rng.random() < .94 else rng.choice([None, 5, True])]}
    return {'args': [scalar()]}


GETID3_SIGNATURES = [b'\x0b\x77', b'ADIF', b'\xff\xf1', b'\xff\xf9', b'\xff\xfb', b'\xff\xfa', b'\xff\xe3', b'ID3', b'OggS', b'fLaC', b'RIFF\x00\x00\x00\x00WAVE', b'RIFF\x00\x00\x00\x00AVI ',
                     b'MThd', b'\x1a\x45\xdf\xa3', b'\x00\x00\x00\x18ftypmp42', b'\x00\x00\x00\x14ftypqt  ', b'FLV\x01', b'GIF89a', b'GIF87a', b'\x89PNG\r\n\x1a\n', b'\xff\xd8\xff\xe0',
                     b'BM', b'PK\x03\x04', b'%PDF-1.4', b'7z\xbc\xaf\x27\x1c', b'MAC ', b'wvpk', b'TTA1', b'TTA2', b'FORM\x00\x00\x00\x00AIFF', b'.snd', b'MP+', b'MPCK', b'\x30\x26\xb2\x75\x8e\x66\xcf\x11',
                     b'RIFX', b'\x00\x00\x01\xba', b'\x00\x00\x01\xb3', b'\x1f\x8b', b'Rar!\x1a\x07', b'\x7fELF', b'MZ', b'II*\x00', b'MM\x00*', b'RIFF\x00\x00\x00\x00WEBP', b'\x00\x00\x01\x00',
                     b'%!PS', b'OggS\x00\x02', b'FWS', b'CWS', b'\x4d\x41\x43\x20', b'Creative Voice File', b'DTSHDHDR', b'\x7f\xfe\x80\x01', b'\xfe\x7f\x01\x80', b'SIT!', b'BZh', b'SZDD', b'\xd0\xcf\x11\xe0']


def getid3_format_program(rng, function):
    name = function.split('::')[1]
    if name == 'GetFileFormatArray':
        return {'inst': {}, 'args': []}
    sig = rng.choice(GETID3_SIGNATURES)
    r = rng.random()
    if r < .55:
        data = sig + bytes(rng.getrandbits(8) for _ in range(rng.randint(0, 40)))
    elif r < .7:
        data = bytes(rng.getrandbits(8) for _ in range(rng.randint(0, 20))) + sig
    elif r < .85:
        data = bytes(rng.getrandbits(8) for _ in range(rng.randint(0, 40)))
    elif r < .92:
        data = b'FILE "track.wav" WAVE\nTRACK 01 AUDIO'
    else:
        data = rng.choice([b'', b'\x00', b'\x40\x30\x20', b'\x51\x22\x60', b'\x01\x2a\x00'])
    args = [hx(data)]
    if rng.random() < .8:
        args.append(hx(rng.choice(['', 'song.mp3', 'a.MP2', 'b.mp1', 'c.mpa', 'x.mpc', 'y.mpp', 'z.mp+', 'd.cue', 'e.CUE', 'f.txt', 'g.mp3\n', 'h.mp4', 'mp3', '.mp3', 'a.cue\n'])))
    return {'inst': {}, 'args': args}


PCLZIP_PATHS = ['a/b/c', '/a/b', 'a/./b', 'a/../b', '../a', 'a/b/..', '/', '', '.', '..', 'a//b', 'a/b/', '/../a', '/a/../../b', 'a/../..', 'a/b/../../..', '/a/b/c/..', 'x', '//a', 'a/.',
                '0', 'dir/sub/file.txt', 'dir/', '../../x/y', 'a/b/../c/./d', '/a/b/../../../c', 'one/two/../../..', 'a/0/b', 'caf\u00e9/x']
PCLZIP_CODES = [0, 1, -1, -2, -3, -4, -5, -6, -7, -8, -9, -10, -11, -12, -13, -14, -15, -16, -17, -18, -19, -20, -21, 2, 99, -99, hx('-3'), hx('x'), None, True, 1.5]


def pclzip_program(rng, function):
    cls, name = function.split('::') if '::' in function else ('pclzip_fn', function)
    path = lambda: hx(rng.choice(PCLZIP_PATHS)) if rng.random() < .94 else rng.choice([None, 0, 5, True])
    if cls == 'pclzip_fn':
        if name == 'PclZipUtilPathReduction':
            return {'fn': True, 'args': [path()]}
        if name == 'PclZipUtilPathInclusion':
            plain = [p for p in PCLZIP_PATHS if p != '.' and not p.startswith('./')]
            pair = rng.choice([('a/b', 'a/b/c'), ('a/b/', 'a/b'), ('/x', '/x/y'), ('a', 'b'), ('', 'x'), ('x', ''), ('a/b', 'a'), ('//a', '/a/b'), ('a//b', 'a/b/c'), ('1', '01'), ('a/b/c', 'a/b/c/'), ('/', '/a')])
            if rng.random() < .5:
                pair = (rng.choice(plain), rng.choice(plain))
            return {'fn': True, 'args': [hx(pair[0]), hx(pair[1])]}
        if name == 'PclZipUtilTranslateWinPath':
            args = [hx(rng.choice(['C:\\dir\\file', 'a/b', '\\\\srv\\share', 'x:y', '', 'a\\b'])) if rng.random() < .94 else rng.choice([None, 5])]
            if rng.random() < .5:
                args.append(rng.choice([True, False]))
            return {'fn': True, 'args': args}
        return {'fn': True, 'args': [rng.choice([77001, 77002, 77003, 77004, 77008, 77012, 77019, 77020, 77021, 77022, 78001, 78004, 78008, 79001, 79003, 79006, 77000, 78000, 79007, 0, 1, -1, hx('77001'), hx('78002'),
                                              77001.0, 77020.5, True, False, None, hx(''), hx('abc'), hx('PCLZIP_OPT_PATH'), 77023, 99999])]}
    ops = []
    for _ in range(rng.choice([0, 0, 1, 2])):
        if rng.random() < .8:
            ops.append({'m': 'privErrorLog', 'a': [rng.choice(PCLZIP_CODES), hx(rng.choice(['boom', '', 'Unable to open', 'x [y]']))]})
        else:
            ops.append({'m': 'privErrorReset', 'a': []})
    spec = {'ctor': [hx(rng.choice(['test.zip', '', '/tmp/a.zip', 'x']))], 'ops': ops, 'memory_limit': hx('-1')}
    if name == '__construct':
        spec['ops'] = []
        spec['ctor'] = [rng.choice([hx('a.zip'), hx(''), 5, None, True, seq([hx('x')])])]
    elif name == 'PclZip':
        spec['ops'] = ops + [{'m': 'PclZip', 'a': [rng.choice([hx('b.zip'), hx(''), 5, None])]}]
    elif name in ('errorName', 'errorInfo'):
        spec['ops'] = ops + [{'m': name, 'a': ([rng.choice([True, False, 1, 0, None, hx('x')])] if rng.random() < .75 else [])}]
    elif name in ('errorCode', 'privErrorReset'):
        spec['ops'] = ops + [{'m': name, 'a': []}]
    elif name == 'privErrorLog':
        args = []
        if rng.random() < .85:
            args.append(rng.choice(PCLZIP_CODES))
            if rng.random() < .8:
                args.append(hx(rng.choice(['boom', '', 'Unable to open', 'x [y]'])))
        spec['ops'] = ops + [{'m': 'privErrorLog', 'a': args}, {'m': 'errorInfo', 'a': [rng.choice([True, False])]}]
    elif name == 'privConvertHeader2FileInfo':
        header = arr([('filename', path()), ('stored_filename', path()), ('size', rng.choice([0, 100, 2**33])), ('compressed_size', rng.choice([0, 50])), ('mtime', rng.choice([0, 1700000000])),
                      ('comment', hx(rng.choice(['', 'c']))), ('external', rng.choice([0, 0x10, 0x20, 0x30, 0x41ED0010, 0x81A40000, 16, hx('16')])), ('index', rng.choice([0, 3])),
                      ('status', hx(rng.choice(['ok', 'skipped']))), ('crc', rng.choice([0, 123456789]))])
        if rng.random() < .15:
            header = arr([('filename', path())])
        info = arr([]) if rng.random() < .7 else arr([('old', 1), ('filename', hx('x'))])
        spec['ops'] = ops + [{'m': name, 'a': [header, info]}]
    elif name == 'privOptionDefaultThreshold':
        spec['memory_limit'] = hx(rng.choice(['512M', '1G', '1024M', '2G', '2048m', '3g', '4194304k', '2000000K', '1073741824', '2147483648', '-1', '1g', ' 1G ', '1500M', '999999K', '8G']))
        options = arr([]) if rng.random() < .6 else rng.choice([arr([(77020, 5)]), arr([(77022, 1)]), arr([(77001, hx('x'))]), arr([(77020, None)]), arr([(77021, 1)])])
        spec['ops'] = ops + [{'m': name, 'a': [options]}]
    else:
        descr = [('filename', path())]
        if rng.random() < .25:
            descr.append(('new_short_name', hx(rng.choice(['short.txt', 'x', ''])))) if rng.random() < .6 else descr.append(('new_full_name', hx(rng.choice(['full/name.txt', '../x', 'a\\b']))))
        options = []
        if rng.random() < .45:
            options.append((77002, hx(rng.choice(['add', 'add/', '/abs', '', 'a/b']))))
        if rng.random() < .45:
            options.append((77003, hx(rng.choice(['dir', 'dir/', './dir', 'a/b', '/a', '', 'a/b/c.txt', '0']))))
        if rng.random() < .2:
            options.append((77004, rng.choice([1, 0, True, hx('1'), hx('0')])))
        spec['ops'] = ops + [{'m': name, 'a': [arr(descr), arr(options)]}]
    return {'pclzip': spec}


def amf_value(rng, depth=0, arrays=True):
    import struct
    def utf(text):
        raw = text.encode()
        return struct.pack('>H', len(raw)) + raw
    kinds = ['double', 'bool', 'string', 'null', 'date', 'long', 'xml']
    if depth < 2:
        kinds += ['object', 'typed'] + (['mixed', 'array'] if arrays else [])
    kind = rng.choice(kinds)
    if kind == 'double':
        return b'\x00' + struct.pack('>d', rng.choice([0.0, 1.5, -2.25, 1e10, 3.14159, 100.0, 1700000000.0]))
    if kind == 'bool':
        return b'\x01' + bytes([rng.choice([0, 1, 2])])
    if kind == 'string':
        return b'\x02' + utf(rng.choice(['', 'hello', 'café', 'a b', '0', 'long string ' * 3]))
    if kind == 'null':
        return b'\x06'
    if kind == 'date':
        return b'\x0b' + struct.pack('>d', 1700000000000.0) + struct.pack('>h', rng.choice([0, 60, -60]))
    if kind == 'long':
        raw = b'long text ' * rng.randint(0, 3)
        return b'\x0d' + struct.pack('>I', len(raw)) + raw
    if kind == 'xml':
        raw = b'<x/>'
        return b'\x0f' + struct.pack('>I', len(raw)) + raw
    def entries(keys):
        out = b''
        for k in keys:
            out += utf(k) + amf_value(rng, depth + 1, arrays)
        return out
    if kind in ('object', 'typed'):
        keys = rng.sample(['a', 'b', 'c', 'duration', 'width', '1', 'x y', '5'], rng.randint(0, 3))
        body = entries(keys) + b'\x00\x00\x09'
        if kind == 'typed':
            return b'\x10' + utf(rng.choice(['Cls', ''])) + body
        return b'\x03' + body
    if kind == 'mixed':
        keys = rng.sample(['0', '1', '2', 'x', '1.5', '10', 'name', '-1'], rng.randint(0, 3))
        return b'\x08' + struct.pack('>I', len(keys)) + entries(keys) + b'\x00\x00\x09'
    count = rng.randint(0, 3)
    return b'\x0a' + struct.pack('>I', count) + b''.join(amf_value(rng, depth + 1, arrays) for _ in range(count))


def flv_program(rng, function):
    cls, name = function.split('::')
    if cls == 'AVCSequenceParameterSetReader':
        r = rng.random()
        if r < .55:
            data = bytes([0x67, 0x42, rng.choice([0, 0x80]), 0x1e]) + bytes(rng.getrandbits(8) for _ in range(rng.randint(0, 20)))
        elif r < .65:
            data = bytes([0x67, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff])
        else:
            data = bytes(rng.getrandbits(8) for _ in range(rng.choice([0, 1, 2, 5, 12, 30])))
        kind = 'avc'
        pool = [('skipBits', [rng.choice([0, 1, 3, 8, 9, 17, -1, -9])]), ('getBit', []), ('getBits', [rng.choice([1, 3, 8, 16, 0])]), ('expGolombUe', []), ('expGolombSe', []), ('readData', [])]
    elif cls == 'AMFReader':
        import struct

        def utf(text):
            raw = text.encode()
            return struct.pack('>H', len(raw)) + raw
        entries = b''.join(utf(k) + amf_value(rng, 1, False) for k in rng.sample(['a', 'b', 'c', '1', 'x y', '5', '0'], rng.randint(0, 3)))
        end = b'\x00\x00\x09' if rng.random() < .8 else rng.choice([b'\x00\x00', b'', b'\x00\x00\x08'])
        if name == 'readArray':
            count = rng.randint(0, 3)
            data = struct.pack('>I', count) + b''.join(amf_value(rng, 1, False) for _ in range(count))
        elif name == 'readMixedArray':
            keys = rng.sample(['0', '1', '2', 'x', '1.5', '10', 'name', '-1', '1e2'], rng.randint(0, 3))
            data = struct.pack('>I', len(keys)) + b''.join(utf(k) + amf_value(rng, 1, False) for k in keys) + end
        elif name == 'readObject':
            data = entries + end
        elif name == 'readTypedObject':
            data = utf(rng.choice(['Cls', ''])) + entries + end
        elif name == 'readDate':
            data = struct.pack('>d', rng.choice([0.0, 1700000000000.0, -1.5])) + struct.pack('>h', rng.choice([0, 60, -60]))
        elif name in ('readLongString', 'readXML'):
            raw = rng.choice([b'', b'abc', b'long text ' * 3])
            data = struct.pack('>I', len(raw)) + raw
        elif name == 'readString':
            data = utf(rng.choice(['', 'hello', 'caf\u00e9', '0']))
        elif name == 'readBoolean':
            data = bytes([rng.choice([0, 1, 2, 255])])
        elif name == 'readDouble':
            data = struct.pack('>d', rng.choice([0.0, 1.5, -2.25, 1e300])) if rng.random() < .8 else bytes(rng.getrandbits(8) for _ in range(rng.choice([0, 3, 8])))
        else:
            arrays_ok = rng.random() < .7
            data = b''.join(amf_value(rng, 0, arrays_ok) for _ in range(rng.randint(1, 2)))
            if not arrays_ok and rng.random() < .25:
                data = data[:rng.randint(0, len(data))]
            if rng.random() < .1:
                data = bytes([rng.choice([4, 5, 7, 9, 12, 14, 17, 99, 255])]) + data
        kind = 'reader'
        pool = [('readData', []), ('readBoolean', []), ('readString', []), ('readDouble', [])]
    else:
        import struct
        data = bytes(rng.getrandbits(8) for _ in range(rng.choice([0, 1, 3, 8, 12, 20])))
        if rng.random() < .4:
            data = struct.pack('>H', 5) + b'hello' + struct.pack('>I', 3) + b'abc' + struct.pack('>d', 2.5)
        kind = 'stream'
        pool = [('readByte', []), ('readInt', []), ('readLong', []), ('read', [rng.choice([0, 2, 5])]), ('peekByte', []), ('readUTF', [])]
    ops = []
    if name != '__construct':
        for _ in range(rng.choice([0, 0, 1, 2]) if kind != 'reader' else 0):
            m, a = rng.choice(pool)
            ops.append({'m': m, 'a': a})
        args = []
        if name == 'read':
            args = [rng.choice([0, 1, 2, 5, 8, 100, -1, -3, hx('3')])]
        elif name == 'skipBits':
            args = [rng.choice([0, 1, 3, 8, 9, 17, 100, -1, -9])]
        elif name == 'getBits':
            args = [rng.choice([0, 1, 3, 8, 16, 20, 32])]
        ops.append({'m': name, 'a': args})
    return {'flv': {'kind': kind, 'bytes': hx(data), 'ops': ops}}


def phpmailer_program2(rng, function):
    name = function.split('::')[1]
    if name == 'utf8CharBoundary':
        text = q_text(rng, 0, 40) if rng.random() < .85 else rng.choice(['', 'plain text without equals', '=ZZ', 'ab=4', '=', 'a=41b', '=7F=80', 'x=41'])
        return {'inst': {}, 'args': [hx(text), rng.choice([0, 1, 2, 3, 4, 5, 6, 8, 10, 15, 20, 30, 50, 75, 100, 500, -1, -5, -50])]}
    if name == 'wrapText':
        qp = rng.random() < .65
        charset = rng.choice(MAIL_CHARSETS)
        if qp:
            utf8 = charset.lower() == 'utf-8'
            length = rng.choice([20, 22, 25, 30, 45, 50, 63, 75, 76, 100, 998] if utf8 else [5, 6, 8, 10, 20, 30, 50, 75])
            words = [q_text(rng, 1, 70, spaces=False) for _ in range(rng.randint(1, 4))]
            text = rng.choice([' ', ' ', '\r\n', '\n']).join(words)
            if rng.random() < .3:
                text += rng.choice(['\r\n', '\n', ''])
        else:
            length = rng.choice([0, 1, 5, 10, 20, 40, 76, 998, -3])
            words = [rng.choice(['alpha', 'beta', 'gamma', 'x', 'delta' * 4, '', 'a' * 30, 'caf\u00e9', '=41', 'end.']) for _ in range(rng.randint(0, 12))]
            text = rng.choice([' ', ' ', '  ', '\r\n', '\n', '\r']).join(words)
        args = [hx(text), length] + ([qp] if qp or rng.random() < .5 else [])
        return {'inst': {'CharSet': hx(charset)}, 'args': args}
    if name == 'base64EncodeWrapMB':
        charset = rng.choice(['utf-8', 'UTF-8', 'iso-8859-1', 'windows-1252', 'us-ascii'])
        utf8 = charset.lower() == 'utf-8'
        if charset == 'us-ascii':
            text = ''.join(rng.choice('abcXYZ 0123456789.,;!') for _ in range(rng.randint(1, 120))).encode()
        elif utf8:
            n = rng.choice([1, 5, 20, 40, 60, 100, 200])
            text = ''.join(rng.choice(MAIL_CHARS) for _ in range(n)).encode()
        else:
            text = bytes(rng.randrange(256) for _ in range(rng.choice([1, 5, 30, 61, 62, 100, 300])))
        args = [hx(text)]
        if rng.random() < .8:
            args.append(rng.choice([hx('\n'), hx('\r\n'), hx(''), hx('<br>'), None, hx(' | '), 5]))
        return {'inst': {'CharSet': hx(charset)}, 'args': args}
    if name in ('encodeHeader', 'addrFormat', 'addrAppend'):
        charset = rng.choice(MAIL_CHARSETS)
        inst = {'CharSet': hx(charset), 'Mailer': hx(rng.choice(['mail', 'smtp', 'sendmail', 'mail', 'smtp'])), 'UseSMTPUTF8': rng.random() < .15}
        if name == 'encodeHeader':
            args = [hx(mail_header_text(rng, charset))]
            if rng.random() < .85:
                args.append(hx(rng.choice(MAIL_POSITIONS)))
            return {'inst': inst, 'args': args}
        def addr():
            a = hx(rng.choice(['a@example.com', 'x.y@z.org', ' padded@x.y ', 'a\r\n@b.c', '', 'user+tag@sub.example.co.uk']))
            r = rng.random()
            if r < .2:
                return seq([a])
            if r < .3:
                return seq([a, hx('')])
            if r < .35:
                return seq([])
            if r < .4:
                return seq([a, rng.choice([None, 5, 0])])
            return seq([a, hx(mail_header_text(rng, charset))])
        if name == 'addrFormat':
            return {'inst': inst, 'args': [addr()]}
        items = [addr() for _ in range(rng.randint(0, 3))]
        return {'inst': inst, 'args': [hx(rng.choice(['To', 'Cc', 'Bcc', 'Reply-To', ''])), seq(items) if rng.random() < .93 else None]}
    if name == 'DKIM_QP':
        pool = ['', 'plain', 'a b', 'a=b', 'a;b', 'a|b', 'caf\u00e9', '\r\n', '~!\x7f', '\x21\x3a\x3b\x3c\x3d\x3e\x7e']
        if rng.random() < .15:
            return {'inst': {}, 'args': [rng.choice([None, 5, 1.5, True, hx(''), seq([])])]}
        if rng.random() < .3:
            return {'inst': {}, 'args': [hx(bytes(rng.randrange(256) for _ in range(rng.randint(0, 20))))]}
        return {'inst': {}, 'args': [hx(rng.choice(pool))]}
    if name == 'DKIM_HeaderC':
        pool = ['From: a@b.c\r\nTo: d@e.f\r\nSubject: Hi', 'Subject: a\r\n\tfolded\r\n  more\r\nX-Y:   spaced   out  ', 'NoColon\r\nStill: here', 'A:b:c', ':empty', 'Mixed-CASE:   VALUE\t\twith\ttabs',
                'a\rb: c\nd: e', '', ':', 'x: y\r\n', '\r\nlead: 1', 'h : v ', ' h: v', 'h\t:\tv', 'a: b\r\n \r\n c: d', 'caf\u00e9: \u00fc']
        if rng.random() < .1:
            return {'inst': {}, 'args': [rng.choice([None, 5, 1.5, True, seq([hx('a: b')])])]}
        return {'inst': {}, 'args': [hx(rng.choice(pool))]}
    if name == 'DKIM_BodyC':
        pool = ['', '0', 'Body text', 'Body\r\n', 'Body\r\n\r\n\r\n', 'a\nb\n\n', 'a\rb\r', ' \r\n', '\r\n', 'x', 'trailing spaces   \r\n', 'caf\u00e9\r\n\r\n']
        if rng.random() < .2:
            return {'inst': {}, 'args': [rng.choice([None, 0, 5, 1.5, True, False, 0.0, seq([]), seq([hx('a')])])]}
        return {'inst': {}, 'args': [hx(rng.choice(pool))]}
    raise KeyError(function)


XML_DECL_ENC = ['UTF-8', 'utf-8', 'ISO-8859-1', 'windows-1252', '', '0', 'x y', 'UTF-16']


def xml_decl_data(rng):
    quote = lambda: rng.choice(['"', "'"])
    sp = lambda: rng.choice([' ', ' ', '  ', '\t', '\r\n', '\n', ''])
    out = rng.choice([' ', ' ', ' ', '\t', '\n', '  ', ''])
    out += rng.choice(['version'] * 8 + ['versio', 'Version', 'VERSION', 'ver'])
    out += sp() + rng.choice(['='] * 9 + [':', '']) + sp()
    q = quote()
    out += q + rng.choice(['1.0', '1.0', '1.1', '2.0', '', '0', '1.0x']) + (q if rng.random() < .93 else '')
    out += sp()
    if rng.random() < .7:
        out += rng.choice(['encoding'] * 8 + ['Encoding', 'encodin'])
        out += sp() + rng.choice(['='] * 9 + ['']) + sp()
        q = quote()
        out += q + rng.choice(XML_DECL_ENC) + (q if rng.random() < .93 else '') + sp()
    if rng.random() < .55:
        out += rng.choice(['standalone'] * 8 + ['standalon', 'Standalone'])
        out += sp() + rng.choice(['='] * 9 + ['']) + sp()
        q = quote()
        out += q + rng.choice(['yes', 'yes', 'no', 'no', 'maybe', '', 'YES', '0']) + (q if rng.random() < .93 else '') + sp()
    if rng.random() < .12:
        out += rng.choice(['junk', '?', ' extra="1"', 'x'])
    return out


def xmldecl_program(rng, method):
    data = xml_decl_data(rng)
    ctor = [hx(data)] if rng.random() < .93 else [rng.choice([None, 5, 1.5, True, seq([]), seq([hx('a')])])]
    if method == '__construct':
        return {'spobj': 'xmldecl', 'ctor': ctor, 'ops': []}
    preset = {}
    n = len(data.encode())
    if method != 'parse' or rng.random() < .3:
        preset['position'] = rng.randint(0, n + 1)
    if method == 'parse' and rng.random() < .3:
        preset['state'] = rng.choice(['before_version_name', 'version_name', 'version_equals', 'version_value', 'encoding_name', 'encoding_equals', 'encoding_value', 'standalone_name',
                                      'standalone_equals', 'standalone_value', 'emit', False])
    if method not in ('parse', 'has_data', 'skip_whitespace', 'get_value') and rng.random() < .5:
        # Start the step at the word it reads when the data has one.
        word = {'version_name': 'version', 'encoding_name': 'encoding', 'standalone_name': 'standalone'}.get(method)
        if word and word in data:
            preset['position'] = data.index(word)
    ops = [[method]]
    if rng.random() < .35:
        ops.append([rng.choice(['parse', 'has_data', 'skip_whitespace', 'get_value'])])
    return {'spobj': 'xmldecl', 'ctor': ctor, 'preset': preset, 'ops': ops}


HTTP_STATUS = ['HTTP/1.1 200 OK', 'HTTP/1.0 404 Not Found', 'http/1.1 301 Moved Permanently', 'HTTP/2 200', 'HTTP/1.1.1 200 OK', 'HTTP/1.1  200   OK  ', 'HTTP/1.1 abc', 'HTTP/ 200 OK',
               'HTTP/1.1 200', 'HTTP/1.1 99999999999999999999 X', 'HTTP/. 200 OK', 'HTTP/1. 200 OK', 'HTTP/.5 200 OK', 'HTTP/1.1\t200\tOK', 'HTTP/1.1 200 OK \t']
HTTP_HEADERS = ['Content-Type: text/html; charset=UTF-8', 'Content-Type: a', 'Set-Cookie: a=1', 'Set-Cookie: b=2', 'X-Folded: one\r\n two\r\n\tthree', 'ETag: "abc"', 'ETag: W/"x y"',
                'X-Quoted: "quoted value"', 'X-Quoted2: "esc \\" aped \\\\ x"', 'X-Empty:', 'X-Spaces:   value   ', 'NoColon', 'Transfer-Encoding: chunked', 'Transfer-Encoding: 0',
                'TRANSFER-ENCODING: Chunked', 'Content-Length: 5', '123: numeric name', 'X-Multi: a, b', 'Location: http://x/y?z="1"', 'X-Tab:\tvalue\twith\ttab', 'Cache-Control: no-cache',
                'Cache-Control: max-age=0', 'X-A: 1\n 2', 'Content-Type: text/xml', 'X-Unterminated: "open quote', 'X-Mixed: a "b c" d', 'X:y:z']
HTTP_BODY = ['', 'Body text', '5\r\nhello\r\n0\r\n\r\n', 'ff\r\n' + 'x' * 255 + '\r\n0\r\n\r\n', '3;ext=1\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n', 'zz\r\nbad', '5\nhello\n0\n', ' 5\r\nhello\r\n0\r\n',
             'ffffffffffffffff\r\nx', '7fffffffffffffff\r\nx', '0\r\n\r\n', '5\r\nhel', '5\r\nhello\r\n', '5\r\nhello\r\n3\r\nabc', 'A\r\n0123456789\r\n0', '1\r\nx\r\n0\r\nTrailer: y\r\n\r\n',
             'a\r\n' + '0' * 10 + '\r\n5\r\nabcde\r\n0\r\n\r\n', '\r\n5\r\nhello\r\n0\r\n']


def http_data(rng):
    eol = rng.choice(['\r\n', '\r\n', '\r\n', '\n'])
    lines = [rng.choice(HTTP_STATUS)] + [rng.choice(HTTP_HEADERS) for _ in range(rng.choice([0, 1, 2, 3, 3, 4, 6]))]
    text = eol.join(lines) + eol
    if rng.random() < .93:
        text += eol
    return text + rng.choice(HTTP_BODY)


def httpparser_program(rng, method):
    if method == 'prepareHeaders':
        blocks = ['HTTP/1.1 200 Connection established\r\nProxy-Agent: x', 'HTTP/1.0 200 Connection established\r\nA: b', 'HTTP/1.1 200 OK\r\nContent-Type: a', 'HTTP/1.1 100 Continue']
        text = '\r\n\r\n'.join(rng.choice(blocks) + ('\r\n' if rng.random() < .7 else '') for _ in range(rng.choice([1, 1, 2, 3, 4])))
        if rng.random() < .3:
            text = text.lower() if rng.random() < .5 else text.replace('HTTP', 'http')
        args = [hx(text)]
        if rng.random() < .8:
            args.append(rng.choice([1, 2, 3, 4, 0, -1, -2, -3, 10, hx('2'), 2.0, 1.5, True, None, hx('x'), seq([])]))
        if rng.random() < .05:
            args[0] = rng.choice([None, 5, seq([])])
        return {'args': args}
    data = http_data(rng)
    ctor = [hx(data)] + ([rng.choice([True, False, 1, 0, hx(''), hx('x')])] if rng.random() < .55 else [])
    if rng.random() < .05:
        ctor[0] = rng.choice([None, 5, 1.5, True, seq([])])
    if rng.random() < .03 and len(ctor) > 1:
        ctor[1] = rng.choice([None, seq([])])
    if method == '__construct':
        return {'spobj': 'httpparser', 'ctor': ctor, 'ops': []}
    raw = data.encode()
    n = len(raw)
    preset = {}
    ops = [[method]]
    if method in ('parse',):
        if rng.random() < .15:
            preset['position'] = rng.randint(0, n)
        if rng.random() < .1:
            preset['state'] = rng.choice(['http_version', 'status', 'reason', 'new_line', 'body', 'name', 'value', 'value_char', 'quote', 'quote_escaped', 'quote_char', 'chunked', 'emit', False])
    elif method in ('add_header', 'replace_header'):
        ops = [['parse'], [method, hx(rng.choice(['set-cookie', 'content-type', 'x-new', '123', 'ETag', ''])), hx(rng.choice(['v', 'two words', '', '0']))]]
        if rng.random() < .3:
            ops = [ops[1], ops[1]]
    elif method in ('body', 'chunked'):
        body_at = raw.find(b'\r\n\r\n')
        preset['position'] = body_at + 4 if body_at >= 0 else rng.randint(0, n)
        if method == 'chunked':
            preset['body'] = hx(rng.choice(HTTP_BODY))
        else:
            ops = [['parse']] if rng.random() < .3 else [[method]]
    elif method in ('http_version',):
        preset['position'] = 0 if rng.random() < .8 else rng.randint(0, n)
    elif method in ('status', 'reason', 'name', 'new_line', 'value', 'value_char', 'quote', 'quote_char', 'quote_escaped', 'linear_whitespace', 'is_linear_whitespace', 'has_data'):
        starts = [i for i in range(n) if i == 0 or raw[i - 1:i] in (b'\n', b' ', b':', b'"', b'\\', b'\t')] or [0]
        preset['position'] = rng.choice(starts) if rng.random() < .85 else rng.randint(0, n + 1)
        if method in ('value', 'quote', 'value_char', 'quote_char', 'quote_escaped'):
            preset['name'] = hx(rng.choice(['etag', 'ETag', 'x', 'content-type', '']))
            preset['value'] = hx(rng.choice(['', 'abc', 'x y']))
        if method == 'new_line':
            preset['name'] = hx(rng.choice(['Name', 'content-type', 'set-cookie', '', 'x']))
            preset['value'] = hx(rng.choice(['', ' v ', 'val\r', 'a b', 'x']))
    if method not in ('add_header', 'replace_header') and rng.random() < .3:
        ops.append([rng.choice(['parse', 'body', 'has_data', 'is_linear_whitespace', 'status', 'reason', 'new_line', 'name', 'value'])])
    return {'spobj': 'httpparser', 'ctor': ctor, 'preset': preset, 'ops': ops}


def gz_member(rng):
    import struct
    import zlib
    body = rng.choice([b'', b'hello', b'hello world ' * 20, bytes(range(256)) * 2, b'\x00' * 100])
    comp = zlib.compressobj(wbits=-15)
    raw = comp.compress(body) + comp.flush()
    flags = rng.choice([0, 0, 0, 1, 2, 4, 8, 16, 2 | 8, 4 | 8 | 16, 4 | 2, 31, 8 | 16 | 2])
    mtime = rng.choice([0, 1, 1700000000, 0xffffffff, 0x80000000])
    header = b'\x1f\x8b\x08' + bytes([flags]) + struct.pack('<I', mtime) + bytes([rng.choice([0, 2, 4]), rng.choice([0, 3, 255])])
    if flags & 4:
        extra = rng.choice([b'', b'ab', b'\x01\x02\x03' * 5])
        header += bytes([rng.choice([65, 0x41, 66]), rng.choice([65, 0, 3])]) + struct.pack('<H', len(extra) + (rng.choice([0, 0, 0, 5]))) + extra
    if flags & 8:
        header += rng.choice([b'file.txt', b'', b'a.b.c']) + b'\x00'
    if flags & 16:
        header += rng.choice([b'a comment', b'', b'x']) + b'\x00'
    if flags & 2:
        crc = zlib.crc32(header) & 0xffff
        if rng.random() < .25:
            crc ^= 1
        header += struct.pack('<H', crc)
    trailer = struct.pack('<II', zlib.crc32(body) & 0xffffffff, (len(body) + (1 if rng.random() < .1 else 0)) & 0xffffffff)
    data = header + raw + trailer
    r = rng.random()
    if r < .08:
        data = data[:rng.randint(0, len(data))]
    elif r < .14:
        data = b'\x1f\x8b\x09' + data[3:]
    elif r < .18:
        data = bytes([data[0] ^ 1]) + data[1:]
    elif r < .22:
        data = data[:3] + bytes([0x20 | data[3]]) + data[4:]
    elif r < .27:
        data = data + b'junk'
    elif r < .32:
        data = data[:-3]
    return data


def gzdecode_program(rng, method):
    r = rng.random()
    data = gz_member(rng) if r < .93 else bytes(rng.randrange(256) for _ in range(rng.randint(0, 30)))
    ctor = [hx(data)] if rng.random() < .96 else [rng.choice([None, 5, seq([])])]
    if method == '__construct':
        return {'spobj': 'gzdecode', 'ctor': ctor, 'ops': []}
    if method == '__set':
        return {'spobj': 'gzdecode', 'ctor': ctor, 'ops': [['set_undefined', hx(rng.choice(['foo', 'compressed_dat', 'Flags', '', 'x y']))]]}
    ops = [['parse']] if rng.random() < .9 else [['parse'], ['parse']]
    return {'spobj': 'gzdecode', 'ctor': ctor, 'ops': ops}


SNIFF_TYPES = ['text/plain', 'text/plain; charset=UTF-8', 'text/plain; charset=utf-8', 'text/plain; charset=ISO-8859-1', 'text/plain; charset=iso-8859-1', 'text/html', 'text/html; charset=utf-8',
               'application/xml', 'text/xml', 'application/rss+xml', 'application/atom+xml; charset=UTF-8', 'image/png', 'image/x-icon', 'IMAGE/JPEG', 'image/svg+xml', 'unknown/unknown',
               'application/unknown', 'Application/Octet-Stream', '', ' text/html ', 'text/plain ;', ';x', 'application/foo+xml', 'TEXT/HTML', 'text/html;charset=x', 'image/', 'application/json']
SNIFF_BODIES = [b'', b'plain text', b'\xfe\xffabc', b'\xff\xfeabc', b'\x00\x00\xfe\xffabc', b'\xef\xbb\xbfabc', b'a\x00b', b'a\x01b', b'a\x09b\x0a', b'a\x0eb', b'a\x1ab', b'a\x1bb', b'a\x1cb',
                b'  <!DOCTYPE html><html>', b'<!doctype HTML>', b'\n\t<HTML>', b'<script>x</script>', b'%PDF-1.4', b'%!PS-Adobe-3.0', b'GIF87a...', b'GIF89a', b'\x89PNG\r\n\x1a\n...',
                b'\xff\xd8\xff\xe0', b'BM6\x00', b'\x00\x00\x01\x00\x01', b'<?xml version="1.0"?><rss version="2.0">', b'<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom">',
                b'<rdf:RDF xmlns:rdf="x">', b'<!-- c --><rss>', b'<!-- unterminated <rss>', b'<!DOCTYPE html><html><body>', b'<!x><feed>', b'<!x', b'<?php echo 1 ?><rss>', b'<? unterminated',
                b'\xef\xbb\xbf<feed>', b' \t\r\n<feed>', b'<rssx>', b'<atom:feed>', b'<html><rss>', b'  ', b'<', b'<!--', b'<!-->', b'<!-->-->']


def sniffer_program(rng, method):
    if method == '__construct':
        if rng.random() < .35:
            return {'spobj': 'sniffer', 'bad': rng.choice([None, 5, 1.5, True, hx('str'), seq([]), obj('plain')]), 'ops': []}
        return {'spobj': 'sniffer', 'headers': [], 'body': hx(b''), 'ops': []}
    headers = []
    if rng.random() < .9:
        headers.append([hx('content-type'), hx(rng.choice(SNIFF_TYPES))])
    if rng.random() < .25:
        headers.append([hx('content-encoding'), hx(rng.choice(['gzip', 'identity', '']))])
    body = rng.choice(SNIFF_BODIES)
    if rng.random() < .2:
        body = rng.choice(SNIFF_BODIES) + rng.choice(SNIFF_BODIES)
    ops = [[method]]
    if method == 'get_type' and rng.random() < .3:
        ops.append(['get_type'])
    return {'spobj': 'sniffer', 'headers': headers, 'body': hx(body), 'ops': ops}


VALUE_FIELDS = {'Author': 3, 'Category': 4, 'Caption': 5, 'Credit': 3, 'Copyright': 2, 'Rating': 2, 'Restriction': 3}
VALUE_METHODS = {cls: [m for m in methods if m != '__construct'] for cls, (path, methods) in VALUE_CLASSES.items()}


def valueobj_program(rng, function):
    cls, method = function.split('::')
    short = cls.split('\\')[-1]
    n = VALUE_FIELDS[short]
    pool = [None, hx(''), hx('0'), hx('text'), hx('http://example.com/x'), hx('a@b.c'), hx('café'), hx('allow'), hx('deny'), hx('1.5'), 5, 0, 1.5, True, False, hx('with "quotes" and \\ back')]
    count = rng.choice([0, 1, 2, n, n, n, n + 1])
    ctor = [rng.choice(pool) if rng.random() < .9 else rng.choice([seq([]), seq([hx('a')])]) for _ in range(count)]
    if method == '__construct':
        return {'spobj': 'valueobj', 'class': cls, 'ctor': ctor, 'ops': []}
    ops = [[method]]
    if method == 'get_label':
        ops = [['get_label']] if rng.random() < .3 else [['get_label', rng.choice([True, False, 1, 0, hx(''), hx('x'), None, 1.5, seq([])])]]
    if rng.random() < .3:
        ops.append([rng.choice(VALUE_METHODS[short])])
    return {'spobj': 'valueobj', 'class': cls, 'ctor': ctor, 'ops': ops}


IXR_STRINGS = ['', 'plain', '0', 'a < b & c > "d" \'e\'', 'café € \U0001f600', 'line\nbreak', '<tag>', '&amp;', '5', '1.5', ' ', 'null\x00byte']
IXR_ISO = ['20240102T03:04:05', '20240102T03:04:05Z', '20240102T03:04:05+0100', '19991231T23:59:59', '', 'abc', '2024', '2024-01-02T03:04:05', '20240102', '99991231T23:59:59', '00000101T00:00:00',
           '20241301T25:61:61', '20240230T00:00:00', '19700101T00:00:00', '20240102T03:04:05.123', '20240102 03:04:05', 'ab240102T03:04:05', '2024010aT03:04:05']
IXR_TIMES = [0, 1, 86399, 86400, 1700000000, 1704164645, -1, -86400, -1e9, 2147483647, 2147483648, 4102444800, 253402300799, 1.0, 1700000000.0, hx('0'), hx('1700000000'), hx(' 42'), hx('1e3'), hx('-5'), hx('12.0'), 951782400]


def ixr_date_value(rng):
    if rng.random() < .55:
        return {'ixr_date': rng.choice(IXR_TIMES)}
    return {'ixr_date': hx(rng.choice(IXR_ISO))}


def ixr_data(rng, depth=0):
    r = rng.random()
    if r < .12:
        return rng.choice([True, False, None])
    if r < .24:
        return rng.choice([0, 1, -1, 42, 2**31, 2**53, 9223372036854775807, -9223372036854775807])
    if r < .34:
        return rng.choice([0.0, 1.5, -2.25, 0.30000000000000004, 1e25, 3.0, 1 / 3, 1e-10, 123456789.123456789, -0.0])
    if r < .52:
        return hx(rng.choice(IXR_STRINGS)) if rng.random() < .93 else hx(rng.choice([b'\xff', b'a\xc3', b'\xe2\x82', b'x\x80y']))
    if depth < 2 and r < .72:
        return seq([ixr_data(rng, depth + 1) for _ in range(rng.randint(0, 3))])
    if depth < 2 and r < .86:
        keys = [hx('a'), hx('b<c'), hx('1'), 1, 0, hx(''), hx('k&v')]
        return arr([(rng.choice(keys), ixr_data(rng, depth + 1)) for _ in range(rng.randint(0, 3))])
    if depth < 2 and r < .91:
        return {'stdclass': [[hx(rng.choice(['x', 'y', 'name'])), ixr_data(rng, depth + 1)] for _ in range(rng.randint(0, 3))]}
    if r < .96:
        return ixr_date_value(rng)
    return {'ixr_base64': hx(rng.choice(['', 'binary\x00data', 'café', 'abc']))}


def ixr_program(rng, function):
    cls, method = function.split('::')
    ops = [[method]]
    if cls == 'IXR_Value':
        data = ixr_data(rng)
        ctor = [data]
        if rng.random() < .2:
            ctor.append(rng.choice([hx('string'), hx('int'), hx('double'), hx('boolean'), hx('struct'), hx('array'), hx('date'), hx('base64'), hx('bogus'), False, None, 0]))
        if method in ('__construct',):
            return {'spobj': 'ixr', 'class': cls, 'ctor': ctor, 'ops': [['getXml']] if rng.random() < .6 else []}
        if method == 'IXR_Value':
            ops = [['IXR_Value', ixr_data(rng)], ['getXml']]
        elif method == 'isStruct':
            ops = [['isStruct', ixr_data(rng)]]
        elif method == 'calculateType':
            ops = [['calculateType'], ['getXml']]
        return {'spobj': 'ixr', 'class': cls, 'ctor': ctor, 'ops': ops}
    if cls == 'IXR_Base64':
        data = hx(rng.choice(['', 'a', 'binary\x00\xff', 'café', 'x' * 100, '0'])) if rng.random() < .9 else rng.choice([None, 5, 1.5, True, seq([hx('a')])])
        if method == 'IXR_Base64':
            ops = [['IXR_Base64', hx(rng.choice(['', 'a', 'binary\x00\xff', 'caf\u00e9', 'x' * 50, '0']))], ['getXml']]
        return {'spobj': 'ixr', 'class': cls, 'ctor': [data], 'ops': ops if method != '__construct' else ([['getXml']] if rng.random() < .5 else [])}
    if cls == 'IXR_Error':
        code = rng.choice([-32700, -32601, 0, 403, hx('4'), 1.5, None, True, hx('x<y'), seq([])])
        message = hx(rng.choice(['', 'Bad <thing> & "quote" \'s', 'café', 'plain'])) if rng.random() < .9 else rng.choice([None, 5, 1.5, True, hx(b'\xff\xfe'), hx(b'a\xc3b'), seq([])])
        if method == 'IXR_Error':
            ops = [['IXR_Error', rng.choice([-32700, 0, 403, hx('4'), 1.5, None, True, hx('x<y')]), hx(rng.choice(['', 'Bad <thing> & "quote" \'s', 'caf\u00e9', 'plain']))], ['getXml']]
        return {'spobj': 'ixr', 'class': cls, 'ctor': [code, message], 'ops': ops if method != '__construct' else ([['getXml']] if rng.random() < .5 else [])}
    if cls == 'IXR_Date':
        time = rng.choice(IXR_TIMES) if rng.random() < .5 else hx(rng.choice(IXR_ISO))
        if rng.random() < .04:
            time = rng.choice([None, True, False])
        ctor = [time]
        if method == 'IXR_Date':
            ops = [['IXR_Date', rng.choice(IXR_TIMES) if rng.random() < .5 else hx(rng.choice(IXR_ISO))], ['getIso']]
        elif method == 'parseTimestamp':
            ops = [['parseTimestamp', rng.choice(IXR_TIMES)], ['getIso']]
        elif method == 'parseIso':
            ops = [['parseIso', hx(rng.choice(IXR_ISO))], ['getIso']]
        elif method == '__construct':
            ops = [['getIso']] if rng.random() < .6 else []
        elif method == 'getTimestamp' and rng.random() < .3:
            ops = [['getTimestamp'], ['parseIso', hx(rng.choice(IXR_ISO))], ['getTimestamp']]
        return {'spobj': 'ixr', 'class': cls, 'ctor': ctor, 'ops': ops}
    if cls == 'IXR_Request':
        method_name = hx(rng.choice(['demo.sayHello', 'wp.getPosts', '', 'a<b>&c', 'méthode', 'x.y.z']))
        args = seq([ixr_data(rng) for _ in range(rng.randint(0, 3))]) if rng.random() < .9 else rng.choice([None, hx('str'), 5])
        if method == 'IXR_Request':
            ops = [['IXR_Request', hx(rng.choice(['re.run', '', 'a<b>&c', 'm\u00e9thode'])), seq([ixr_data(rng) for _ in range(rng.randint(0, 3))])], ['getXml']]
        elif method == '__construct':
            ops = [['getXml']] if rng.random() < .5 else []
        return {'spobj': 'ixr', 'class': cls, 'ctor': [method_name, args], 'ops': ops}
    raise KeyError(function)


def ixr_xml_value(rng, depth=0):
    r = rng.random()
    if r < .1:
        return '<int>%s</int>' % rng.choice(['0', '42', ' -7 ', '9223372036854775807', '99999999999999999999', 'abc', '', '1.9', '0x1f', '1e3', '+5'])
    if r < .15:
        return '<i4>%s</i4>' % rng.choice(['1', '-2', '3x'])
    if r < .22:
        return '<double>%s</double>' % rng.choice(['1.5', '-0.25', '1e10', ' 3 ', 'x', '', '.5', '1.', 'INF', '0.1'])
    if r < .38:
        return '<string>%s</string>' % rng.choice(['hello', '  padded  ', '', 'a &lt; b &amp; c', 'café', 'line\nbreak', 'cr\r\nlf', 'tab\t', '&#65;&#x42;', '<![CDATA[raw <b> & text]]>', '0'])
    if r < .46:
        return '<boolean>%s</boolean>' % rng.choice(['1', '0', 'true', 'false', ' ', '', '0.0', '00'])
    if r < .52:
        return '<dateTime.iso8601>%s</dateTime.iso8601>' % rng.choice(['20240102T03:04:05', ' 19991231T23:59:59 ', '', 'garbage', '1700000000', '20240102T03:04:05+0100'])
    if r < .58:
        return '<base64>%s</base64>' % rng.choice(['aGVsbG8=', 'aGVsbG8', 'a G V s\nbG8=', '', '!!!!', 'YQ==', 'YQ=', '=YQ==', 'YWJj\nZGVm'])
    if r < .64:
        return rng.choice(['bare text', ' ', '', ' spaced ', '0', '12'])
    if depth < 3 and r < .82:
        items = ''.join('<value>%s</value>' % ixr_xml_value(rng, depth + 1) for _ in range(rng.randint(0, 3)))
        return '<array><data>%s</data></array>' % items
    if depth < 3:
        members = ''.join('<member><name>%s</name><value>%s</value></member>' % (rng.choice(['a', 'b', ' padded ', '1', '', 'x&amp;y', 'k']), ixr_xml_value(rng, depth + 1)) for _ in range(rng.randint(0, 3)))
        return '<struct>%s</struct>' % members
    return '<string>deep</string>'


def ixr_message_text(rng):
    r = rng.random()
    decl = rng.choice(['', '', '<?xml version="1.0"?>\n', '<?xml version="1.0" encoding="UTF-8"?>', '  <?xml version="1.0"?>  ', '\n\n'])
    if r < .5:
        params = ''.join('<param><value>%s</value></param>' % ixr_xml_value(rng) for _ in range(rng.randint(0, 3)))
        root = rng.choice(['methodCall', 'methodCall', 'methodResponse'])
        name = '<methodName>%s</methodName>' % rng.choice(['demo.sayHello', ' wp.getPosts ', '', 'a&lt;b']) if root == 'methodCall' else ''
        return decl + '<%s>%s<params>%s</params></%s>' % (root, name, params, root) + rng.choice(['', '\n', '  '])
    if r < .62:
        fault = '<fault><value><struct><member><name>faultCode</name><value><int>%s</int></value></member><member><name>faultString</name><value><string>%s</string></value></member></struct></value></fault>' % (rng.choice(['4', '-32700', 'x']), rng.choice(['Too many parameters.', '', 'a &amp; b']))
        return decl + rng.choice(['<methodResponse>%s</methodResponse>', '%s']) % fault if False else decl + '<methodResponse>%s</methodResponse>' % fault
    if r < .68:
        return decl + '<fault><value><string>not a struct</string></value></fault>'
    if r < .72:
        return decl + '<methodResponse><fault><value><string>x</string></value></fault></methodResponse>'
    if r < .74:
        return decl + '<methodResponse><fault></fault></methodResponse>'
    if r < .8:
        return rng.choice(['', ' ', '<?xml version="1.0"?>', '<?xml version="1.0"?>\n<!DOCTYPE methodResponse>', '<!DOCTYPE methodResponse SYSTEM "x.dtd"><methodResponse/>', '<response/>', '<methodResponse', '<methodResponse>',
                            '<methodResponse></methodCall>', '<methodResponse/><methodResponse/>', 'junk<methodResponse/>', '<!-- c --><methodResponse/>', '<methodResponse>&nbsp;</methodResponse>',
                            '<methodResponse>a<b</methodResponse>', '<methodResponse a="1" a="2"/>', '<methodResponse/>trailing', '<methodResponseX/>', '<methodCall/>', '<methodCall><methodName>x</methodName></methodCall>',
                            '<methodResponse><params><param><value><int>1</int></value></param></params></methodResponse>' * 2, '<methodResponse>\xff</methodResponse>', '<methodResponse>café</methodResponse>'])
    if r < .85:
        return decl + '<methodResponse><params>' + '<param><value><i4>1</i4></value></param>' * rng.randint(1, 5) + '</params></methodResponse>'
    return decl + '<methodResponse><params><param><value><struct><member><name>x</name><value><array><data><value><string>deep</string></value><value><int>2</int></value></data></array></value></member></struct></value></param></params></methodResponse>'


def ixrmsg_program(rng, method):
    msg = ixr_message_text(rng)
    ctor = [hx(msg.encode('utf-8', 'surrogateescape') if isinstance(msg, str) else msg)] if rng.random() < .96 else [rng.choice([None, 5, 1.5, True, seq([]), seq([hx('x')])])]
    if method == '__construct':
        return {'spobj': 'ixr', 'class': 'IXR_Message', 'ctor': ctor, 'ops': []}
    if method == 'IXR_Message':
        return {'spobj': 'ixr', 'class': 'IXR_Message', 'ctor': ctor, 'ops': [['IXR_Message', hx(ixr_message_text(rng))], ['parse']]}
    if method == 'parse':
        return {'spobj': 'ixr', 'class': 'IXR_Message', 'ctor': ctor, 'ops': [['parse']] if rng.random() < .9 else [['parse'], ['parse']]}
    tags = ['int', 'i4', 'double', 'string', 'dateTime.iso8601', 'value', 'boolean', 'base64', 'data', 'struct', 'member', 'name', 'methodName', 'methodCall', 'methodResponse', 'fault', 'param', 'params', 'other']
    texts = ['42', ' 7 ', '1.5', 'text', '', '0', 'aGk=', '20240102T03:04:05', ' spaced ', 'abc']
    ops = []
    for _ in range(rng.randint(1, 8)):
        kind = rng.choice(['tag_open', 'cdata', 'tag_close', method, method])
        if kind == 'cdata':
            ops.append(['cdata', None, hx(rng.choice(texts))])
        else:
            ops.append([kind, None, hx(rng.choice(tags)), seq([])])
    if method == 'cdata':
        ops.insert(0, ['tag_open', None, hx(rng.choice(tags)), seq([])])
    return {'spobj': 'ixr', 'class': 'IXR_Message', 'ctor': [hx('')], 'ops': ops}


URI_STRINGS = ['http://user:pass@Example.COM:8080/a b/c?x=1 2#frag ment', 'HTTPS://h:443/', 'http://h:80', 'ftp://h:21/x', '//host/path', '/just/path', 'mailto:a@b.c', 'http://[::1]:8080/', 'http:///x',
               'http://h:99999/', 'a:b', '?q=1&r=2', '#f', 'http://u@h', 'http://:p@h', 'http://h?q#f', 'http://h/%zz%41%4', 'http://h/\u00fcn\u00ef', 'x://a/b%C3%A9', '//h//x', '///x', 'http://h//a//b',
               'http://h', 'https://h:80', 'http://h:0/', 'relative/path', 'rel/path?x', 'http://user%40x:p%3Aw@h/', "http://h/a'b(c)d*e+f,g;h=i", 'http://h/a#b#c', 'http://h/?a?b', 'file:///etc/hosts',
               'HTTP://HOST', 'urn:isbn:0451450523', 'http://h/ ', 'http://h/%', 'http://h/%2', '//', 'http://', 'http://h:/p', 'x', '0', 'http://h/0', 'http://u:p@h:1/a?b#c']
URI_PARTS = ['', 'http', 'HTTPS', 'ftp', 'a b', 'h', 'EXAMPLE.org', 'user', 'us er', 'p:w', 'a@b', '/a/b', 'a b/c', '//x', '/', 'x=1&y=2', 'a b', 'q?r', 'frag', 'f#g', '%41', '%zz', '%', '\u00e9', '!$&\'()*+,;=', ':@/', '[::1]']


def uri_value(rng):
    return hx(rng.choice(URI_STRINGS))


def uri_arg(rng):
    r = rng.random()
    if r < .86:
        return hx(rng.choice(URI_PARTS))
    return rng.choice([None, 5, 1.5, True, seq([hx('a')]), hx('0')])


def uri_program(rng, function):
    method = function.split('::')[1]
    ctor = [uri_value(rng)] if rng.random() < .95 else rng.choice([[], [None], [5], [seq([])], [hx('')]])
    if method == '__construct':
        return {'uri': 1, 'ctor': ctor, 'ops': [['__toString']] if rng.random() < .5 else []}
    ports = [None, 0, 80, 443, 8080, 65535, 65536, -1, hx('8080'), hx('x'), 1.5, True, False, seq([]), hx(''), hx('443')]
    def call(name):
        if name == 'withUserInfo':
            return [name, uri_arg(rng)] + ([uri_arg(rng)] if rng.random() < .7 else [])
        if name == 'withPort':
            return [name, rng.choice(ports)]
        if name in ('withScheme', 'withHost', 'withPath', 'withQuery', 'withFragment', 'filterPath', 'filterQueryAndFragment'):
            return [name, uri_arg(rng)]
        if name == 'filterPort':
            return [name, rng.choice(ports)]
        if name == 'createUriString':
            return [name] + [hx(rng.choice(URI_PARTS + ['http:', '//a'])) if rng.random() < .93 else rng.choice([None, 5, seq([])]) for _ in range(5)]
        if name == 'isNonStandardPort':
            return [name, hx(rng.choice(['http', 'https', 'ftp', ''])), rng.choice([80, 443, 21, 0, -1, hx('80'), hx('x'), 1.5, None])]
        if name == 'rawurlencodeMatchZero':
            return [name, seq([hx(rng.choice(URI_PARTS))]) if rng.random() < .85 else rng.choice([hx('a'), None, seq([]), seq([5]), seq([None]), arr([('x', hx('y'))])])]
        return [name]
    if method in ('createUriString', 'isNonStandardPort', 'rawurlencodeMatchZero'):
        return {'uri': 1, 'ctor': ctor, 'ops': [call(method)]}
    ops = [call(method)]
    if method.startswith('with') or method.startswith('filter'):
        ops = [call(method)] + ([call(rng.choice(['withScheme', 'withHost', 'withPort', 'withPath']))] if rng.random() < .5 else []) + ([[rng.choice(['__toString', 'getAuthority', 'getPath'])]] if rng.random() < .5 else [])
    elif rng.random() < .35:
        ops = [call(rng.choice(['withScheme', 'withHost', 'withPort', 'withPath', 'withUserInfo', 'withQuery', 'withFragment'])), call(method)]
    return {'uri': 1, 'ctor': ctor, 'ops': ops}


PSR_HEADER_NAMES = ['Content-Type', 'X-Custom', 'Host', 'host', 'ACCEPT', 'accept', '123', 'X Bad', '', 'a:b', 'Set-Cookie', 'X-Multi', 'caf\u00e9', "x'y", 'a_b', '~!#$%&*+.^`|-', 'X-Trail\n']
PSR_HEADER_VALUES = ['text/html', ' padded \t', 'a\nb', 'tab\tx', 'caf\u00e9', 'x\n', '', '0', '1.5', 'ctl\x01', 'del\x7f', 'it\'s', 'x' * 30, '\x80\xff', ' ', '\t', 'a, b']


def psr_header_value(rng):
    r = rng.random()
    if r < .6:
        return hx(rng.choice(PSR_HEADER_VALUES))
    if r < .75:
        return seq([hx(rng.choice(PSR_HEADER_VALUES)) for _ in range(rng.randint(1, 3))])
    if r < .8:
        return seq([])
    return rng.choice([5, 1.5, 0, None, True, False, seq([5, hx('a')]), seq([None]), seq([seq([])]), arr([('a', hx('b'))])])


def psr_headers(rng):
    items = []
    for _ in range(rng.randint(0, 3)):
        name = rng.choice(PSR_HEADER_NAMES) if rng.random() < .93 else rng.choice([5, 0])
        items.append((hx(name) if isinstance(name, str) else name, psr_header_value(rng)))
    return arr(items)


PSR_URIS = ['http://example.com/path?x=1', 'https://h:8443/a b', 'http://u:p@Host:80/', '/relative', '', 'http://h', 'http://[::1]/x', '//h/p', 'mailto:a@b.c', 'http://h:99999/', 'x://y:0/z', 'http://h/%zz']


def psr_uri_arg(rng, allow_bad=True):
    r = rng.random()
    if r < .55:
        return hx(rng.choice(PSR_URIS))
    if r < .92:
        return {'psr_uri': hx(rng.choice([u for u in PSR_URIS if u != 'http://h:99999/']))}
    return rng.choice([None, 5, seq([]), True]) if allow_bad else hx('http://h')


def psr_body_arg(rng):
    r = rng.random()
    if r < .25:
        return None
    if r < .4:
        return hx('')
    if r < .7:
        return hx(rng.choice(['body text', 'caf\u00e9', '0', 'x' * 50]))
    if r < .85:
        return {'psr_stream': hx(rng.choice(['stream body', '']))}
    return rng.choice([5, 0, False, 1.5, seq([]), True])


def psr7_program(rng, function):
    cls, method = function[len(PSR7_NS):].split('::')
    is_request = cls in ('Request', 'RequestTrait') or (cls == 'MessageTrait' and rng.random() < .5)
    if is_request:
        class_name = 'Request'
        ctor = [hx(rng.choice(['GET', 'post', 'PUT', '', 'ge t']))] if rng.random() < .97 else [rng.choice([None, 5, seq([])])]
        ctor += [psr_uri_arg(rng)]
        if rng.random() < .8:
            ctor += [psr_headers(rng) if rng.random() < .95 else rng.choice([hx('x'), None, 5])]
            if rng.random() < .6:
                ctor += [psr_body_arg(rng)]
                if rng.random() < .4:
                    ctor += [hx(rng.choice(['1.0', '1.1', '2', ''])) if rng.random() < .9 else rng.choice([None, seq([])])]
    else:
        class_name = 'Response'
        ctor = []
        if rng.random() < .9:
            ctor = [rng.choice([200, 404, 100, 599, 0, 600, 418, 511, hx('201'), hx('x'), 2.0, True, None, seq([])])]
            if rng.random() < .8:
                ctor += [psr_headers(rng) if rng.random() < .95 else rng.choice([hx('x'), None, 5])]
                if rng.random() < .6:
                    ctor += [psr_body_arg(rng)]
                    if rng.random() < .5:
                        ctor += [hx(rng.choice(['1.0', '1.1', '2', ''])) if rng.random() < .9 else rng.choice([None, seq([])])]
                        if rng.random() < .6:
                            ctor += [rng.choice([hx('Custom'), hx(''), None, 5, seq([])])]
    if method == '__construct':
        return {'psr7': 1, 'class': class_name, 'ctor': ctor, 'ops': [['getHeaders']] if rng.random() < .3 else []}
    name_arg = lambda: hx(rng.choice(PSR_HEADER_NAMES)) if rng.random() < .93 else rng.choice([None, 5, seq([])])
    def call(m):
        if m == 'withProtocolVersion':
            return [m, rng.choice([hx('1.0'), hx('1.1'), hx('2'), 2, 1.1, True, None, seq([]), hx('')])]
        if m in ('hasHeader', 'getHeader', 'getHeaderLine', 'withoutHeader'):
            return [m, name_arg()]
        if m in ('withHeader', 'withAddedHeader', 'validateAndTrimHeader'):
            return [m, name_arg(), psr_header_value(rng)]
        if m == 'setHeaders':
            return [m, psr_headers(rng) if rng.random() < .95 else None]
        if m == 'withBody':
            return [m, rng.choice([{'psr_stream': hx('new body')}, {'psr_current': 'stream'}, {'psr_current': 'stream'}, hx('text'), None])]
        if m == 'withRequestTarget':
            return [m, hx(rng.choice(['/path', '*', 'http://h/x', '', 'a b', 'tab\t', 'nl\n', '/p?q=1'])) if rng.random() < .93 else rng.choice([None, 5])]
        if m == 'withMethod':
            return [m, hx(rng.choice(['GET', 'post', '', 'a b'])) if rng.random() < .93 else rng.choice([None, 5])]
        if m == 'withUri':
            uri = rng.choice([{'psr_uri': hx(rng.choice(PSR_URIS[:6]))}, {'psr_current': 'uri'}, hx('http://x'), None])
            return [m, uri] + ([rng.choice([True, False, 1, 0, None, hx('')])] if rng.random() < .7 else [])
        if m == 'withStatus':
            return [m, rng.choice([200, 404, 99, 600, 301, hx('500'), hx('abc'), hx('200x'), 2.5, True, None, seq([])])] + ([rng.choice([hx(''), hx('Custom'), None, 5, seq([])])] if rng.random() < .7 else [])
        return [m]
    ops = [call(method)]
    if rng.random() < .5:
        ops = [call(rng.choice(['withHeader', 'withAddedHeader', 'withProtocolVersion'] + (['withUri', 'withMethod'] if class_name == 'Request' else ['withStatus'])))] + ops
    if rng.random() < .3:
        ops.append(['getHeaders'])
    return {'psr7': 1, 'class': class_name, 'ctor': ctor, 'ops': ops}


SR_QUERIES = ['', 'a=1&b=2', 'a.b=1&a%20c=2&x[]=1&x[]=2', 'k=&=v&noval', 'a[b][c]=1', '0=zero&1=one']
SR_ATTR_NAMES = ['id', 'user', '0', '', 'null_val', 'café', 'missing']
SR_ARRAY_POOL = [
    arr([]),
    arr([('k', hx('v'))]),
    arr([('a', 1), ('b', None), ('c', True)]),
    seq([hx('x'), hx('y')]),
    arr([('nested', arr([('inner', hx('ok'))]))]),
]


def psr7_server_program(rng, method):
    uri_str = rng.choice([
        'http://example.com/path?' + rng.choice(SR_QUERIES),
        'https://h:8443/p?' + rng.choice(SR_QUERIES),
        '/rel?' + rng.choice(SR_QUERIES),
        'http://h:99999/',
    ])
    uri = hx(uri_str) if rng.random() < .7 else {'psr_uri': hx('http://example.com/p?' + rng.choice(SR_QUERIES))}
    ctor = [
        hx(rng.choice(['GET', 'POST', 'PUT', ''])) if rng.random() < .94 else rng.choice([None, 5, seq([])]),
        uri if rng.random() < .95 else rng.choice([None, 5]),
    ]
    if rng.random() < .85:
        ctor += [psr_headers(rng) if rng.random() < .94 else rng.choice([hx('bad'), None])]
        if rng.random() < .75:
            ctor += [psr_body_arg(rng)]
            if rng.random() < .65:
                ctor += [hx(rng.choice(['1.0', '1.1', '2'])) if rng.random() < .92 else rng.choice([None, seq([])])]
                if rng.random() < .8:
                    ctor += [rng.choice(SR_ARRAY_POOL) if rng.random() < .88 else rng.choice([hx('bad'), 5, None])]
    if method == '__construct':
        return {'psr7_server': 1, 'ctor': ctor, 'ops': [['getServerParams'], ['getQueryParams']]}
    attr_name = lambda: hx(rng.choice(SR_ATTR_NAMES)) if rng.random() < .88 else rng.choice([None, 5, seq([])])
    attr_val = lambda: rng.choice([hx('val'), 42, None, True, False, seq([1, 2]), arr([('x', hx('y'))])])
    arr_or_bad = lambda: rng.choice(SR_ARRAY_POOL) if rng.random() < .85 else rng.choice([hx('x'), 5, None, True])
    def call(m):
        if m in ('withUploadedFiles', 'withCookieParams', 'withQueryParams'):
            return [m, arr_or_bad()]
        if m == 'withParsedBody':
            return [m, rng.choice([arr([('a', 1)]), None, obj('plain'), hx('str'), 5, True, 1.5])]
        if m == 'getAttribute':
            return [m, attr_name()] + ([attr_val()] if rng.random() < .6 else [])
        if m == 'withAttribute':
            return [m, attr_name(), attr_val()]
        if m == 'withoutAttribute':
            return [m, attr_name()]
        return [m]
    ops = []
    if rng.random() < .65:
        ops.append(['withAttribute', hx(rng.choice(['id', 'null_val', '0'])), rng.choice([hx('v1'), None, 99])])
    if rng.random() < .4:
        ops.append(call(rng.choice(['withCookieParams', 'withQueryParams', 'withParsedBody', 'withUploadedFiles'])))
    ops.append(call(method))
    if method.startswith('with') and rng.random() < .5:
        getter = {'withUploadedFiles': 'getUploadedFiles', 'withCookieParams': 'getCookieParams',
                  'withQueryParams': 'getQueryParams', 'withParsedBody': 'getParsedBody',
                  'withAttribute': 'getAttributes', 'withoutAttribute': 'getAttributes'}[method]
        ops.append([getter])
    return {'psr7_server': 1, 'ctor': ctor, 'ops': ops}


STREAM_BODIES = ['', 'hello', 'abcdef', 'line1\nline2', 'café', '0', 'x' * 64, '\x00\x01\xff']
STREAM_META_KEYS = ['wrapper_type', 'stream_type', 'mode', 'seekable', 'eof', 'unread_bytes', 'timed_out', 'blocked', 'nonexistent']


def psr7_stream_program(rng, method):
    if method == 'openZvalStream':
        body = hx(rng.choice(STREAM_BODIES))
        ops = [
            ['getSize'],
            ['tell'],
            ['eof'],
            ['read', rng.choice([1, 2, 4, 10, 0, -1, hx('2')])],
            ['tell'],
            ['eof'],
            ['seek', rng.choice([0, 2, -1, 100, -2]), rng.choice([0, 1, 2, 99])],
            ['write', rng.choice([hx('XY'), hx(''), hx('12345'), 99])],
            ['fstat_size'],
            ['set_blocking', rng.choice([True, False])],
            ['ftruncate', rng.choice([0, 2, 4, 10])],
            ['getSize'],
            ['getMetadata', hx(rng.choice(STREAM_META_KEYS + ['uri']))],
            ['__toString'],
        ]
        return {'psr7_stream': 1, 'mode': 'zval', 'ctor': [body], 'ops': ops}
    if method == '__construct':
        if rng.random() < .6:
            ctor = [{'psr_res': {'kind': 'mem', 'data': hx(rng.choice(STREAM_BODIES))}}]
        elif rng.random() < .5:
            return {'psr7_stream': 1, 'mode': 'new', 'files': {'f.txt': hx(rng.choice(STREAM_BODIES))},
                    'ctor': [{'psr_res': {'kind': 'file', 'file': 'f.txt', 'mode': rng.choice(['r', 'r+', 'w', 'w+', 'a', 'a+'])}}],
                    'ops': [['isReadable'], ['isWritable'], ['isSeekable'], ['getSize']]}
        else:
            ctor = [rng.choice([hx('not-a-res'), 5, None, True, seq([])])]
        return {'psr7_stream': 1, 'mode': 'new', 'ctor': ctor, 'ops': [['isReadable'], ['isWritable'], ['isSeekable'], ['tell'], ['getSize']]}
    if method == 'create':
        r = rng.random()
        if r < .35:
            ctor = [hx(rng.choice(STREAM_BODIES))]
            ops = [['getSize'], ['__toString'], ['create_check', {'psr_current': 1}]]
        elif r < .55:
            ctor = [{'psr_res': {'kind': 'mem', 'data': hx(rng.choice(STREAM_BODIES))}}]
            ops = [['getSize'], ['getContents']]
        elif r < .7:
            ctor = [{'psr_stream': hx(rng.choice(STREAM_BODIES))}]
            ops = [['getSize'], ['__toString']]
        elif r < .8:
            ctor = []
            ops = [['getSize'], ['__toString']]
        else:
            ctor = [rng.choice([5, None, True, False, 1.5, seq([])])]
            ops = []
        return {'psr7_stream': 1, 'mode': 'create', 'ctor': ctor, 'ops': ops}
    # For all other Stream / StreamTrait methods, pick memory, zval, or file backing.
    r = rng.random()
    extra = {}
    if r < .6:
        mode = 'create'
        ctor = [hx(rng.choice(STREAM_BODIES))]
    elif r < .8:
        mode = 'zval'
        ctor = [hx(rng.choice(STREAM_BODIES))]
    else:
        mode = 'file'
        ctor = []
        extra = {'files': {'f.txt': hx(rng.choice(STREAM_BODIES))}, 'file': 'f.txt',
                 'fmode': rng.choice(['r', 'r+', 'w', 'w+'])}
    def call(m):
        if m == 'seek':
            return ['seek', rng.choice([0, 1, 3, -1, 10, -2, hx('1'), None]), rng.choice([0, 1, 2, 99, hx('0')])]
        if m == 'write':
            return ['write', rng.choice([hx('AB'), hx(''), hx('hello'), 123, None])]
        if m == 'read':
            return ['read', rng.choice([1, 2, 5, 100, 0, -1, hx('2'), None])]
        if m == 'getMetadata':
            if mode == 'create':
                return ['getMetadata', rng.choice([None, hx(''), hx('0'), hx('uri'), hx(rng.choice(STREAM_META_KEYS)), 5, True])]
            return ['getMetadata', rng.choice([hx(rng.choice(STREAM_META_KEYS)), 5, True])]
        if m == 'getUri':
            if mode == 'file':
                return ['getSize']
            return ['getUri']
        return [m]
    ops = []
    if rng.random() < .35:
        ops.append(call(rng.choice(['read', 'seek', 'write', 'getSize'])))
    if rng.random() < .25 and method not in ('close', '__destruct', 'detach'):
        ops.append(rng.choice([['detach'], ['close']]))
    ops.append(call(method))
    if rng.random() < .4:
        ops.append(rng.choice([['eof'], ['tell'], ['getSize']]))
    return {'psr7_stream': 1, 'mode': mode, 'ctor': ctor, 'ops': ops, **extra}


def psr7_upload_program(rng, method):
    files = {'src.txt': hx(rng.choice(['hello upload', '', 'binary\x00data', 'café']))}
    err = rng.choice([0, 0, 0, 0, 1, 2, 3, 4, 6, 7, 8, 5, -1, hx('0'), None]) if (method == '__construct' or rng.random() < .3) else 0
    size = rng.choice([12, 0, 100, -1, hx('12'), None, 1.5]) if (method == '__construct' and rng.random() < .35) else rng.choice([0, 12, 42])
    cname = rng.choice([None, hx('file.txt'), hx(''), 5, seq([])]) if (method == '__construct' and rng.random() < .3) else rng.choice([None, hx('doc.pdf'), hx('')])
    ctype = rng.choice([None, hx('text/plain'), hx(''), 5]) if (method == '__construct' and rng.random() < .3) else rng.choice([None, hx('image/png')])
    src_kind = rng.random()
    if src_kind < .45:
        src = {'psr_stream': hx(rng.choice(['stream payload', '', 'café']))}
    elif src_kind < .75:
        src = {'tmp_path': 'src.txt'}
    elif src_kind < .85:
        src = {'psr_res': {'kind': 'mem', 'data': hx('res payload')}}
    else:
        src = rng.choice([hx(''), None, 5, seq([])])
    ctor = [src, size, err, cname, ctype]
    watch = ['src.txt', 'dst.txt', 'dst2.txt']
    if method == '__construct':
        return {'psr7_upload': 1, 'files': files, 'ctor': ctor, 'ops': [['getError'], ['getSize'], ['getClientFilename'], ['getClientMediaType']], 'watch': watch}
    ops = []
    if method == 'moveTo':
        target = rng.choice([{'tmp_path': 'dst.txt'}, {'tmp_path': 'dst.txt'}, hx(''), None, 5])
        ops.append(['moveTo', target])
        if rng.random() < .5:
            ops.append(['moveTo', {'tmp_path': 'dst2.txt'}])
        if rng.random() < .4:
            ops.append(['getStream'])
    elif method in ('getStream', 'validateActive'):
        if rng.random() < .35:
            ops.append(['moveTo', {'tmp_path': 'dst.txt'}])
        ops.append([method])
    else:
        ops.append([method])
    return {'psr7_upload': 1, 'files': files, 'ctor': ctor, 'ops': ops, 'watch': watch}


def psr7_factory_program(rng, method):
    files = {'a.txt': hx('alpha beta'), 'empty.txt': hx('')}
    if method == 'createRequest':
        args = [
            hx(rng.choice(['GET', 'POST', ''])) if rng.random() < .9 else rng.choice([None, seq([])]),
            psr_uri_arg(rng),
        ]
    elif method == 'createResponse':
        r = rng.random()
        if r < .2:
            args = []
        elif r < .55:
            args = [rng.choice([200, 404, 201, 418, 999, hx('204'), hx('bad'), None, seq([])])]
        else:
            args = [rng.choice([200, 404, 500, 418, 999]), rng.choice([hx(''), hx('Custom'), 5, None, seq([])])]
    elif method == 'createServerRequest':
        args = [
            hx(rng.choice(['GET', 'POST'])) if rng.random() < .9 else rng.choice([None, seq([])]),
            psr_uri_arg(rng),
        ]
        if rng.random() < .7:
            args.append(rng.choice(SR_ARRAY_POOL) if rng.random() < .85 else rng.choice([hx('bad'), None, 5]))
    elif method == 'createStream':
        args = [] if rng.random() < .25 else [rng.choice([hx(''), hx('hello'), hx('café'), 123, None, seq([])])]
    elif method == 'createStreamFromFile':
        r = rng.random()
        if r < .45:
            args = [{'tmp_path': rng.choice(['a.txt', 'empty.txt'])}] + ([hx(rng.choice(['r', 'r+', 'rb', 'w', 'w+', 'a', 'a+']))] if rng.random() < .7 else [])
        elif r < .65:
            args = [hx(''), hx('r')]
        elif r < .8:
            args = [hx('/nonexistent_wprs_factory_xyz'), hx(rng.choice(['z', '', 'r', 'q']))]
        else:
            args = [rng.choice([None, seq([])]), hx('r')]
    elif method == 'createStreamFromResource':
        r = rng.random()
        if r < .55:
            args = [{'psr_res': {'kind': 'mem', 'data': hx(rng.choice(STREAM_BODIES))}}]
        elif r < .75:
            args = [{'psr_res': {'kind': 'file', 'file': 'a.txt', 'mode': rng.choice(['r', 'r+'])}}]
        else:
            args = [rng.choice([hx('str'), 5, None, seq([])])]
    elif method == 'createUploadedFile':
        st = {'psr_stream': hx(rng.choice(['payload', '', '12345']))} if rng.random() < .85 else rng.choice([hx('bad'), None, 5])
        args = [st]
        if rng.random() < .8:
            args.append(rng.choice([None, 10, 0, hx('5'), seq([])]))
            if rng.random() < .75:
                args.append(rng.choice([0, 4, 5, hx('0'), seq([])]))
                if rng.random() < .65:
                    args.append(rng.choice([None, hx('a.txt'), seq([])]))
                    if rng.random() < .6:
                        args.append(rng.choice([None, hx('text/plain'), seq([])]))
    else:  # createUri
        args = [] if rng.random() < .2 else [rng.choice([hx(rng.choice(PSR_URIS)), None, seq([])])]
    return {'psr7_factory': 1, 'files': files, 'ops': [[method] + args]}


SP_ENC_LINKS = [
    None, hx(''), hx('http://example.com/a.mp3'), hx('https://example.com/v/clip.MP4?q=1'),
    hx('http://example.com/movie.flv'), hx('http://example.com/anim.swf'),
    hx('http://example.com/clip.wmv'), hx('http://example.com/song.aac'),
    hx('http://example.com/track.wav'), hx('http://example.com/noext'),
    hx('http://example.com/dir/'), hx('http://example.com/a.tar.gz'),
    hx('http://example.com/foo.spl'), hx('http://example.com/bar.mov'),
    hx('http://example.com/baz.m4a'), hx('http://example.com/x.3gp'),
]
SP_ENC_TYPES = [
    None, hx('audio/mpeg'), hx('AUDIO/MP3'), hx('video/mp4'), hx('video/x-flv'),
    hx('application/x-shockwave-flash'), hx('video/x-ms-wmv'), hx('audio/wav'),
    hx('image/png'), hx('text/plain'), hx(''),
]


def sp_val(cls, args):
    return {'sp_val': [cls, args]}


def sp_enclosure_program(rng, method):
    opt_s = lambda pool: rng.choice([None] + [hx(x) for x in pool])
    captions = rng.choice([None, seq([]), seq([sp_val('SimplePie\\Caption', [hx('text/plain'), hx('en'), hx('0'), hx('10'), hx('hi')])])])
    categories = rng.choice([None, seq([]), seq([sp_val('SimplePie\\Category', [hx('news'), None, hx('News')])])])
    copyright_obj = rng.choice([None, sp_val('SimplePie\\Copyright', [hx('http://c.example'), hx('CC')])])
    credits = rng.choice([None, seq([]), seq([sp_val('SimplePie\\Credit', [hx('author'), None, hx('Alice')])])])
    hashes = rng.choice([None, seq([]), seq([hx('md5:abc'), hx('sha1:def')])])
    keywords = rng.choice([None, seq([]), seq([hx('rust'), hx('rss')])])
    ratings = rng.choice([None, seq([]), seq([sp_val('SimplePie\\Rating', [hx('urn:simple'), hx('nonadult')])])])
    restrictions = rng.choice([None, seq([]), seq([sp_val('SimplePie\\Restriction', [hx('allow'), hx('country'), hx('us')])])])
    thumbnails = rng.choice([None, seq([]), seq([hx('http://example.com/t1.jpg'), hx('http://example.com/t2.jpg')])])
    ctor = [
        rng.choice(SP_ENC_LINKS),
        rng.choice(SP_ENC_TYPES),
        rng.choice([None, 0, 1, 524288, 1048576, 2500000, -100]),
        None,
        opt_s(['128', '320']),
        captions,
        categories,
        rng.choice([None, 1, 2, 6]),
        copyright_obj,
        credits,
        opt_s(['A clip', '']),
        rng.choice([None, 0, 65, 3661]),
        opt_s(['sample', 'full', 'nonstop', 'clip']),
        opt_s(['24', '29.97']),
        hashes,
        opt_s(['360', '720']),
        keywords,
        opt_s(['en', 'fr']),
        opt_s(['audio', 'video', 'image']),
        opt_s(['http://example.com/player']),
        ratings,
        restrictions,
        opt_s(['44.1', '48']),
        thumbnails,
        opt_s(['Episode 1', '']),
        opt_s(['640', '1280']),
    ]
    if method == '__construct' and rng.random() < .2:
        idx = rng.choice([0, 2, 5, 8])
        ctor[idx] = rng.choice([seq([]), obj('plain'), hx('not-int')])
    if method == '__construct':
        return {'sp_enclosure': 1, 'ctor': ctor, 'ops': [['get_link'], ['get_handler'], ['get_real_type'], ['__toString']]}
    if method in ('get_caption', 'get_category', 'get_credit', 'get_hash', 'get_keyword', 'get_rating', 'get_restriction', 'get_thumbnail'):
        arg = rng.choice([[], [0], [1], [-1], [5], [hx('0')], [hx('bad')], [None]])
        ops = [[method] + arg]
    elif method == 'get_duration':
        ops = [['get_duration'] + rng.choice([[], [False], [True], [1], [0], [seq([])]])]
    elif method == 'get_real_type':
        ops = [['get_real_type'] + rng.choice([[], [False], [True], [1], [seq([])]])]
    elif method in ('embed', 'native_embed'):
        opt_choices = [
            hx(''),
            hx('width:640,height:360,loop:true,bgcolor:#000000,alt:Download,altclass:dl'),
            hx('width:auto,height:auto,widescreen:true,mediaplayer:/mp.swf,audio:/a.png,video:/v.png'),
            hx('width:auto,height:360,widescreen:true'),
            hx('width:auto,height:360'),
            hx('width:480,height:auto,widescreen:true'),
            hx('width:480,height:auto'),
            arr([('width', 320), ('height', 240), ('loop', hx('true')), ('mediaplayer', hx('/p.swf')), ('alt', hx('Click')), ('altclass', hx('btn'))]),
            arr([('width', hx('auto')), ('height', hx('auto')), ('widescreen', True), ('audio', hx('/a.jpg')), ('video', hx('/v.jpg'))]),
            arr([('width', hx('auto')), ('height', 180), ('widescreen', False)]),
            5,
            None,
        ]
        opt = rng.choice(opt_choices)
        if method == 'native_embed':
            ops = [['native_embed'] + ([] if rng.random() < .2 else [opt])]
        else:
            native_arg = [] if rng.random() < .35 else [rng.choice([False, True, 1, 0, seq([])])]
            ops = [['embed', opt] + native_arg]
    else:
        ops = [[method]]
    return {'sp_enclosure': 1, 'ctor': ctor, 'ops': ops}


AI_ENUM_CLASSES = [
    (f'{AI_NS}Files\\Enums\\FileTypeEnum', [('INLINE', 'inline', 'inline'), ('REMOTE', 'remote', 'remote')]),
    (f'{AI_NS}Files\\Enums\\MediaOrientationEnum', [('SQUARE', 'square', 'square'), ('LANDSCAPE', 'landscape', 'landscape'), ('PORTRAIT', 'portrait', 'portrait')]),
    (f'{AI_NS}Messages\\Enums\\MessagePartChannelEnum', [('CONTENT', 'content', 'content'), ('THOUGHT', 'thought', 'thought')]),
    (f'{AI_NS}Messages\\Enums\\MessagePartTypeEnum', [('TEXT', 'text', 'text'), ('FILE', 'file', 'file'), ('FUNCTION_CALL', 'function_call', 'functionCall'), ('FUNCTION_RESPONSE', 'function_response', 'functionResponse')]),
    (f'{AI_NS}Messages\\Enums\\MessageRoleEnum', [('USER', 'user', 'user'), ('MODEL', 'model', 'model')]),
    (f'{AI_NS}Messages\\Enums\\ModalityEnum', [('TEXT', 'text', 'text'), ('DOCUMENT', 'document', 'document'), ('IMAGE', 'image', 'image'), ('AUDIO', 'audio', 'audio'), ('VIDEO', 'video', 'video')]),
    (f'{AI_NS}Operations\\Enums\\OperationStateEnum', [('STARTING', 'starting', 'starting'), ('PROCESSING', 'processing', 'processing'), ('SUCCEEDED', 'succeeded', 'succeeded'), ('FAILED', 'failed', 'failed'), ('CANCELED', 'canceled', 'canceled')]),
    (f'{AI_NS}Providers\\Enums\\ProviderTypeEnum', [('CLOUD', 'cloud', 'cloud'), ('SERVER', 'server', 'server'), ('CLIENT', 'client', 'client')]),
    (f'{AI_NS}Providers\\Enums\\ToolTypeEnum', [('FUNCTION_DECLARATIONS', 'function_declarations', 'functionDeclarations'), ('WEB_SEARCH', 'web_search', 'webSearch')]),
    (f'{AI_NS}Providers\\Http\\Enums\\HttpMethodEnum', [('GET', 'GET', 'GET'), ('POST', 'POST', 'POST'), ('PUT', 'PUT', 'PUT'), ('PATCH', 'PATCH', 'PATCH'), ('DELETE', 'DELETE', 'DELETE'), ('HEAD', 'HEAD', 'HEAD'), ('OPTIONS', 'OPTIONS', 'OPTIONS'), ('CONNECT', 'CONNECT', 'CONNECT'), ('TRACE', 'TRACE', 'TRACE')]),
    (f'{AI_NS}Providers\\Http\\Enums\\RequestAuthenticationMethod', [('API_KEY', 'api_key', 'apiKey')]),
    (f'{AI_NS}Providers\\Models\\Enums\\CapabilityEnum', [('TEXT_GENERATION', 'text_generation', 'textGeneration'), ('IMAGE_GENERATION', 'image_generation', 'imageGeneration'), ('CHAT_HISTORY', 'chat_history', 'chatHistory')]),
    (f'{AI_NS}Providers\\Models\\Enums\\OptionEnum', [('INPUT_MODALITIES', 'inputModalities', 'inputModalities'), ('TEMPERATURE', 'temperature', 'temperature'), ('MAX_TOKENS', 'maxTokens', 'maxTokens')]),
    (f'{AI_NS}Results\\Enums\\FinishReasonEnum', [('STOP', 'stop', 'stop'), ('LENGTH', 'length', 'length'), ('TOOL_CALLS', 'tool_calls', 'toolCalls'), ('ERROR', 'error', 'error')]),
]


def ai_enum_program(rng, full_class, method):
    if full_class.endswith('HttpMethodEnum'):
        cls, items = AI_ENUM_CLASSES[9]
    elif full_class.endswith('RequestAuthenticationMethod'):
        cls, items = AI_ENUM_CLASSES[10]
    elif full_class.endswith('OptionEnum'):
        cls, items = AI_ENUM_CLASSES[12]
    else:
        cls, items = rng.choice(AI_ENUM_CLASSES)
    const_name, val, camel = rng.choice(items)
    other_cls, other_items = rng.choice(AI_ENUM_CLASSES)
    _, other_val, _ = rng.choice(other_items)
    if method == '__construct':
        return {'ai_enum': 1, 'class': cls, 'init': ['construct', hx(val), hx(const_name)], 'ops': [['__get', hx('value')], ['__get', hx('name')], ['__toString']]}
    if method == 'determineClassEnumerations':
        return {'ai_enum': 1, 'class': cls, 'ops': [['determineClassEnumerations', hx(cls)]]}
    if method == 'getConstants':
        return {'ai_enum': 1, 'class': cls, 'ops': [['getConstants']]}
    if method == 'cases':
        return {'ai_enum': 1, 'class': cls, 'ops': [['cases']]}
    if method == 'getValues':
        return {'ai_enum': 1, 'class': cls, 'ops': [['getValues']]}
    if method == 'camelCaseToConstant':
        sample = rng.choice([hx('textGeneration'), hx('GET'), hx('apiKey'), hx('outputMediaAspectRatio'), hx('aBC'), hx(''), hx('foo_bar'), hx('x'), 5, None, seq([])])
        return {'ai_enum': 1, 'class': cls, 'ops': [['camelCaseToConstant', sample]]}
    if method == 'getInstance':
        a0 = rng.choice([hx(val), hx('custom'), None, seq([])])
        a1 = rng.choice([hx(const_name), hx('CUSTOM'), None, seq([])])
        return {'ai_enum': 1, 'class': cls, 'ops': [['getInstance', a0, a1]]}
    if method in ('from', 'tryFrom', 'isValidValue'):
        arg = rng.choice([hx(val), hx(val), hx('invalid'), hx(''), hx(const_name), 5, None, seq([])])
        return {'ai_enum': 1, 'class': cls, 'ops': [[method, arg]]}
    if method == '__callStatic':
        mname = rng.choice([hx(camel), hx(camel), hx('nonExistent'), hx(''), None, seq([])])
        margs = rng.choice([seq([]), seq([1]), None])
        return {'ai_enum': 1, 'class': cls, 'ops': [['__callStatic', mname, margs]]}
    init = ['from', hx(val)]
    if method == '__get':
        prop = rng.choice([hx('value'), hx('name'), hx('other'), hx(''), None, seq([])])
        ops = [['__get', prop]]
    elif method == '__set':
        prop = rng.choice([hx('value'), hx('name'), hx('other'), None])
        ops = [['__set', prop, hx('x')]]
    elif method == '__call':
        _, _, camel2 = rng.choice(items)
        is_name = 'is' + camel2[0].upper() + camel2[1:]
        mname = rng.choice([hx(is_name), hx(is_name), hx('isNope'), hx('nope'), hx('is'), None, seq([])])
        margs = rng.choice([seq([]), None])
        ops = [['__call', mname, margs]]
    elif method == 'equals':
        other = rng.choice([
            {'ai_enum': [cls, hx(val)]},
            {'ai_enum': [other_cls, hx(other_val)]},
            hx(val),
            hx('other'),
            5,
            None,
            True,
        ])
        ops = [['equals', other]]
    elif method == 'is':
        other = rng.choice([
            {'ai_enum': [cls, hx(val)]},
            {'ai_enum': [other_cls, hx(other_val)]},
            hx(val),
            None,
            5,
        ])
        ops = [['is', other]]
    else:
        ops = [[method]]
    return {'ai_enum': 1, 'class': cls, 'init': init, 'ops': ops}


def ai_dto_program(rng, full_class, method):
    dto_classes = [
        f'{AI_NS}Tools\\DTO\\FunctionDeclaration',
        f'{AI_NS}Tools\\DTO\\FunctionCall',
        f'{AI_NS}Tools\\DTO\\FunctionResponse',
        f'{AI_NS}Tools\\DTO\\WebSearch',
    ]
    cls = rng.choice(dto_classes) if full_class.endswith('AbstractDataTransferObject') else full_class
    short = cls.rsplit('\\', 1)[-1]
    def valid_ctor():
        if short == 'FunctionDeclaration':
            p = rng.choice([None, arr([]), arr([('type', hx('object')), ('properties', arr([]))])])
            return [hx(rng.choice(['get_weather', 'fn', ''])), hx(rng.choice(['Gets weather', ''])), p]
        if short == 'FunctionCall':
            id_v, name_v = rng.choice([(hx('call_1'), hx('fn')), (hx('call_2'), None), (None, hx('fn'))])
            return [id_v, name_v, rng.choice([None, arr([]), arr([('x', 1)]), hx('raw'), 42, True])]
        if short == 'FunctionResponse':
            id_v, name_v = rng.choice([(hx('call_1'), hx('fn')), (hx('call_2'), None), (None, hx('fn'))])
            return [id_v, name_v, rng.choice([None, arr([]), arr([('ok', True)]), hx('done'), 0])]
        return [rng.choice([seq([]), seq([hx('a.com'), hx('b.org')])]), rng.choice([seq([]), seq([hx('bad.com')])])]
    if method == '__construct':
        if rng.random() < .35:
            if short == 'FunctionDeclaration':
                ctor = rng.choice([[None, hx('d')], [hx('n'), None], [hx('n'), hx('d'), hx('bad')], [123, 456, None]])
            elif short == 'FunctionCall':
                ctor = rng.choice([[None, None], [None, None, arr([])], [seq([]), hx('fn')], [hx('id'), seq([])]])
            elif short == 'FunctionResponse':
                ctor = rng.choice([[None, None, hx('r')], [seq([]), hx('fn'), 1], [hx('id'), seq([]), 1]])
            else:
                ctor = rng.choice([[hx('bad')], [seq([]), hx('bad')], [None, seq([])]])
        else:
            ctor = valid_ctor()
        return {'ai_dto': 1, 'class': cls, 'ctor': ctor, 'ops': [['toArray'], ['jsonSerialize']]}
    if method == 'getJsonSchema':
        return {'ai_dto': 1, 'class': cls, 'ops': [['getJsonSchema']]}
    if method in ('fromArray', 'isArrayShape'):
        if short == 'FunctionDeclaration':
            payload = rng.choice([
                arr([('name', hx('f')), ('description', hx('d'))]),
                arr([('name', hx('f')), ('description', hx('d')), ('parameters', arr([]))]),
                arr([('name', hx('f')), ('description', hx('d')), ('parameters', arr([('type', hx('object'))]))]),
                arr([('name', hx('f'))]),
                arr([]),
                arr([('name', 123), ('description', hx('d'))]),
                hx('not-array'),
            ])
        elif short == 'FunctionCall':
            payload = rng.choice([
                arr([('id', hx('1')), ('name', hx('f')), ('args', arr([('k', 1)]))]),
                arr([('id', hx('1'))]),
                arr([('name', hx('f'))]),
                arr([]),
                arr([('id', 123)]),
                hx('not-array'),
            ])
        elif short == 'FunctionResponse':
            payload = rng.choice([
                arr([('id', hx('1')), ('name', hx('f')), ('response', hx('ok'))]),
                arr([('name', hx('f')), ('response', None)]),
                arr([('id', hx('1'))]),
                arr([('response', hx('ok'))]),
                arr([]),
                hx('not-array'),
            ])
        else:
            payload = rng.choice([
                arr([]),
                arr([('allowedDomains', seq([hx('a.com')]))]),
                arr([('allowedDomains', seq([hx('a.com')])), ('disallowedDomains', seq([hx('b.com')]))]),
                arr([('allowedDomains', hx('bad'))]),
                hx('not-array'),
            ])
        return {'ai_dto': 1, 'class': cls, 'ops': [[method, payload]]}
    if method == 'validateFromArrayData':
        data = rng.choice([arr([('a', 1), ('b', None)]), arr([('a', 1)]), arr([]), hx('bad')])
        req = rng.choice([seq([hx('a'), hx('b')]), seq([hx('a')]), seq([]), seq([hx('x'), hx('y')]), hx('bad')])
        return {'ai_dto': 1, 'class': cls, 'ops': [['validateFromArrayData', data, req]]}
    if method == 'convertEmptyArraysToObjects':
        data = rng.choice([
            arr([]),
            arr([('p', arr([])), ('a', arr([]))]),
            seq([arr([]), arr([('k', 1)])]),
            hx('scalar'),
            5,
        ])
        schema = rng.choice([
            arr([('type', hx('object'))]),
            arr([('type', hx('array')), ('items', arr([('type', hx('object'))]))]),
            arr([('type', hx('object')), ('properties', arr([('p', arr([('type', hx('object'))])), ('a', arr([('type', hx('array'))]))]))]),
            arr([('oneOf', seq([arr([('type', hx('object'))]), arr([('type', hx('string'))])]))]),
            arr([('anyOf', seq([arr([('type', hx('object')), ('properties', arr([('p', arr([('type', hx('object'))]))]))])]))]),
            hx('bad'),
        ])
        return {'ai_dto': 1, 'class': cls, 'ctor': valid_ctor(), 'ops': [['convertEmptyArraysToObjects', data, schema]]}
    return {'ai_dto': 1, 'class': cls, 'ctor': valid_ctor(), 'ops': [[method]]}


def ai_tok_exc_program(rng):
    r = rng.random()
    if r < .2:
        ctor = []
    elif r < .45:
        ctor = [rng.choice([hx('limit reached'), hx(''), 42, None, seq([])])]
    elif r < .85:
        ctor = [hx('limit reached'), rng.choice([None, 0, 4096, -1, hx('100'), hx('bad'), seq([])])]
    else:
        ctor = [hx('msg'), 100, rng.choice([None, hx('bad'), 5])]
    return {'ai_tok_exc': 1, 'ctor': ctor}


AI_VALID_MIMES = [
    'text/plain', 'text/html', 'text/csv', 'text/markdown', 'image/png', 'image/jpeg',
    'image/svg+xml', 'audio/mpeg', 'audio/wav', 'video/mp4', 'video/quicktime',
    'application/pdf', 'application/json', 'application/msword',
    'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    'application/zip', 'font/woff2', 'application/octet-stream', 'IMAGE/PNG',
    'Text/Plain', 'application/x-custom',
]
AI_BAD_MIMES = [
    '', 'text', 'text/', '/plain', 'text/plain; charset=utf-8', 'text/plain ',
    ' text/plain', 'a/b/c', '-bad/type', 'bad/-type', 'text/pla in', 'text/plain\n',
]
AI_EXTS = [
    'txt', 'TXT', '.png', 'jpg', 'jpeg', 'pdf', 'docx', 'mp3', 'mp4', 'woff2',
    'svg', 'json', 'csv', 'unknownext', '', '.html', '7z',
]


def ai_mime_program(rng, method):
    if method == '__construct':
        arg = rng.choice([hx(x) for x in AI_VALID_MIMES + AI_BAD_MIMES] + [5, None, seq([])])
        return {'ai_mime': 1, 'init': ['construct', arg], 'ops': [['__toString'], ['isImage'], ['isDocument']]}
    if method == 'isValid':
        arg = rng.choice([hx(x) for x in AI_VALID_MIMES + AI_BAD_MIMES] + [5, None, seq([])])
        return {'ai_mime': 1, 'ops': [['isValid', arg]]}
    if method == 'fromExtension':
        arg = rng.choice([hx(x) for x in AI_EXTS] + [5, None, seq([])])
        return {'ai_mime': 1, 'ops': [['fromExtension', arg]]}
    base = hx(rng.choice(AI_VALID_MIMES))
    if method == 'isType':
        p = rng.choice([hx('image'), hx('text'), hx('audio'), hx('video'), hx('application'), hx('IMAGE'), hx(''), 5, None, seq([])])
        ops = [['isType', p]]
    elif method == 'equals':
        other = rng.choice([
            {'ai_mime': hx(rng.choice(AI_VALID_MIMES[:8]))},
            hx(rng.choice(AI_VALID_MIMES[:8] + AI_BAD_MIMES[:4])),
            5, 1.5, True, None, seq([]), obj('plain'),
        ])
        ops = [['equals', other]]
    else:
        ops = [[method]]
    return {'ai_mime': 1, 'init': ['construct', base], 'ops': ops}


def ai_file_program(rng, method):
    files = {
        'note.txt': hx('hello file'),
        'pic.png': hx('fakepngdata'),
        'noext': hx('plain'),
        'doc.pdf': hx('%PDF-1.4'),
    }
    def valid_ctor():
        k = rng.random()
        if k < .35:
            url = rng.choice([
                'https://example.com/a.png', 'http://example.com/song.mp3?x=1',
                'https://example.com/clip.mp4#frag', 'https://example.com/doc.pdf',
                'https://example.com/noext',
            ])
            mime = hx(rng.choice(['image/png', 'audio/mpeg', 'application/pdf', 'text/plain'])) if url.endswith('noext') or rng.random() < .4 else None
            return [hx(url)] + ([mime] if mime is not None else [])
        if k < .65:
            uri = rng.choice([
                'data:image/png;base64,aGVsbG8=',
                'data:text/plain;charset=utf-8;base64,d29ybGQ=',
                'data:audio/mpeg;base64,AAAA',
                'data:video/mp4;base64,BBBB',
                'data:application/pdf;base64,Q0ND',
                'data:base64,aGVsbG8=',
            ])
            mime = hx('text/plain') if uri == 'data:base64,aGVsbG8=' else (hx('image/jpeg') if rng.random() < .25 else None)
            return [hx(uri)] + ([mime] if mime is not None else [])
        if k < .85:
            f = rng.choice(['note.txt', 'pic.png', 'doc.pdf', 'noext'])
            mime = hx('text/plain') if f == 'noext' else (hx('text/markdown') if rng.random() < .2 else None)
            return [{'tmp_path': f}] + ([mime] if mime is not None else [])
        b64 = rng.choice(['aGVsbG8=', 'd29ybGQ=', ''])
        return [hx(b64), hx(rng.choice(['text/plain', 'image/png', 'audio/wav', 'video/mp4', 'application/pdf']))]

    if method == '__construct':
        if rng.random() < .35:
            ctor = rng.choice([
                [hx('https://example.com/noext')],
                [hx('ftp://example.com/a.png')],
                [hx('not valid base64!!!')],
                [hx('aGVsbG8=')],
                [hx('data:base64,aGVsbG8=')],
                [hx('data:image/png;base64,aGVsbG8='), hx('bad-mime')],
                [{'tmp_path': 'noext'}],
                [None],
                [hx('https://example.com/a.png'), seq([])],
            ])
        else:
            ctor = valid_ctor()
        return {'ai_file': 1, 'files': files, 'ctor': ctor, 'ops': [['toArray'], ['getDataUri'], ['isInline'], ['isRemote']]}
    if method == 'getJsonSchema':
        return {'ai_file': 1, 'ops': [['getJsonSchema']]}
    if method in ('fromArray', 'isArrayShape'):
        payload = rng.choice([
            arr([('fileType', hx('remote')), ('mimeType', hx('image/png')), ('url', hx('https://example.com/a.png'))]),
            arr([('fileType', hx('remote')), ('url', hx('https://example.com/a.png'))]),
            arr([('fileType', hx('inline')), ('mimeType', hx('text/plain')), ('base64Data', hx('aGVsbG8='))]),
            arr([('fileType', hx('inline')), ('base64Data', hx('data:image/png;base64,aGVsbG8='))]),
            arr([('fileType', hx('inline'))]),
            arr([('mimeType', hx('image/png')), ('url', hx('https://example.com/a.png'))]),
            arr([]),
            hx('not-array'),
        ])
        return {'ai_file': 1, 'ops': [[method, payload]]}
    if method == 'isUrl':
        cand = rng.choice([
            hx('https://example.com/a.png'), hx('HTTP://EXAMPLE.COM/x'), hx('ftp://example.com/x'),
            hx('not a url'), hx(''), hx('http://'), hx('https://ex.com:8080/a?b=1#c'),
            hx('javascript:alert(1)'), hx('data:text/plain;base64,YQ=='), None, seq([]),
        ])
        return {'ai_file': 1, 'ctor': [hx('https://example.com/a.png')], 'ops': [['isUrl', cand]]}
    if method == 'convertFileToBase64':
        cand = rng.choice([
            {'tmp_path': 'note.txt'}, {'tmp_path': 'pic.png'}, {'tmp_path': 'doc.pdf'},
            hx('/nonexistent_wprs_ai_file_xyz.txt'), hx(''), None, seq([]),
        ])
        return {'ai_file': 1, 'files': files, 'ctor': [hx('https://example.com/a.png')], 'ops': [['convertFileToBase64', cand]]}
    if method == 'determineMimeType':
        p = rng.choice([None, hx('image/png'), hx('bad'), hx('text/plain'), seq([])])
        e = rng.choice([None, hx('audio/mpeg'), hx('text/plain;charset=utf-8'), hx('invalid')])
        u = rng.choice([None, hx('https://example.com/a.jpg?q=1'), hx('/tmp/file.PDF'), hx('https://example.com/noext'), hx('https://example.com/a.unknown')])
        return {'ai_file': 1, 'ctor': [hx('https://example.com/a.png')], 'ops': [['determineMimeType', p, e, u]]}
    if method == 'detectAndProcessFile':
        c = valid_ctor() if rng.random() < .7 else rng.choice([
            [hx('not-valid!!!')], [hx('aGVsbG8=')], [hx('https://example.com/noext')], [None],
        ])
        c = c + [None] if len(c) == 1 else c  # private method: two required parameters
        return {'ai_file': 1, 'files': files, 'ctor': valid_ctor(), 'ops': [['detectAndProcessFile'] + c, ['toArray']]}
    if method == 'isMimeType':
        arg = rng.choice([hx('image'), hx('text'), hx('audio'), hx('video'), hx('application'), hx(''), 5, None, seq([])])
        return {'ai_file': 1, 'files': files, 'ctor': valid_ctor(), 'ops': [['isMimeType', arg]]}
    return {'ai_file': 1, 'files': files, 'ctor': valid_ctor(), 'ops': [[method]]}


def ai_model_config_program(rng, method):
    mod_cls = f'{AI_NS}Messages\\Enums\\ModalityEnum'
    ft_cls = f'{AI_NS}Files\\Enums\\FileTypeEnum'
    or_cls = f'{AI_NS}Files\\Enums\\MediaOrientationEnum'
    mod_enum = lambda v: {'ai_enum': [mod_cls, hx(v)]}
    ft_enum = lambda v: {'ai_enum': [ft_cls, hx(v)]}
    or_enum = lambda v: {'ai_enum': [or_cls, hx(v)]}
    fn_decl = lambda n, d, p=None: {'ai_fn_decl': [hx(n), hx(d)] + ([p] if p is not None else [])}
    ws_obj = lambda a=None, d=None: {'ai_web_search': [a if a is not None else seq([]), d if d is not None else seq([])]}

    if method == 'getJsonSchema':
        return {'ai_model_config': 1, 'ops': [['getJsonSchema']]}
    if method in ('fromArray', 'isArrayShape'):
        payload = rng.choice([
            arr([]),
            arr([
                ('outputModalities', seq([hx('text'), hx('image')])),
                ('systemInstruction', hx('be helpful')),
                ('candidateCount', 2),
                ('maxTokens', 512),
                ('temperature', 0.7),
                ('topP', 0.9),
                ('topK', 40),
                ('stopSequences', seq([hx('END'), hx('STOP')])),
                ('presencePenalty', 0.1),
                ('frequencyPenalty', -0.2),
                ('logprobs', True),
                ('topLogprobs', 5),
                ('functionDeclarations', seq([arr([('name', hx('f1')), ('description', hx('d1'))])])),
                ('webSearch', arr([('allowedDomains', seq([hx('a.com')]))])),
                ('outputFileType', hx('inline')),
                ('outputMimeType', hx('application/json')),
                ('outputSchema', arr([('type', hx('object'))])),
                ('outputMediaOrientation', hx('landscape')),
                ('outputMediaAspectRatio', hx('16:9')),
                ('outputSpeechVoice', hx('alloy')),
                ('customOptions', arr([('k', hx('v'))])),
            ]),
            arr([('outputMediaOrientation', hx('square')), ('outputMediaAspectRatio', hx('16:9'))]),
            arr([('outputMediaOrientation', hx('portrait')), ('outputMediaAspectRatio', hx('3:4'))]),
            arr([('outputMediaAspectRatio', hx('bad'))]),
            arr([('outputModalities', seq([hx('invalid')]))]),
            arr([('outputFileType', hx('bad'))]),
            arr([('temperature', hx('not-float'))]),
            arr([('maxTokens', hx('100'))]),
            arr([('outputSchema', arr([('type', hx('object'))]))]),
            arr([('customOptions', arr([]))]),
            hx('not-array'),
        ])
        return {'ai_model_config': 1, 'ops': [[method, payload]]}

    def sample_setter(m):
        if m == 'setOutputModalities':
            return [m, rng.choice([seq([mod_enum('text'), mod_enum('image')]), seq([]), arr([('a', mod_enum('text'))]), hx('bad'), None])]
        if m == 'setSystemInstruction':
            return [m, rng.choice([hx('sys prompt'), hx(''), 42, None, seq([])])]
        if m in ('setCandidateCount', 'setMaxTokens', 'setTopK', 'setTopLogprobs'):
            return [m, rng.choice([1, 0, 100, -5, hx('10'), hx('bad'), 1.5, None, seq([])])]
        if m in ('setTemperature', 'setTopP', 'setPresencePenalty', 'setFrequencyPenalty'):
            return [m, rng.choice([0.0, 0.7, 1, -0.5, hx('0.5'), hx('bad'), True, None, seq([])])]
        if m == 'setStopSequences':
            return [m, rng.choice([seq([hx('END')]), seq([]), arr([('a', hx('x'))]), hx('bad'), None])]
        if m == 'setLogprobs':
            return [m, rng.choice([True, False, 1, 0, hx('yes'), None, seq([])])]
        if m == 'setFunctionDeclarations':
            return [m, rng.choice([seq([fn_decl('f', 'desc'), fn_decl('g', 'desc2', arr([('type', hx('object'))]))]), seq([]), arr([('a', fn_decl('f', 'd'))]), hx('bad'), None])]
        if m == 'setWebSearch':
            return [m, rng.choice([ws_obj(seq([hx('a.com')]), seq([hx('b.com')])), ws_obj(), hx('bad'), None, arr([])])]
        if m == 'setOutputFileType':
            return [m, rng.choice([ft_enum('inline'), ft_enum('remote'), mod_enum('text'), hx('inline'), None])]
        if m == 'setOutputMimeType':
            return [m, rng.choice([hx('application/json'), hx('text/plain'), hx(''), 5, None, seq([])])]
        if m == 'setOutputSchema':
            return [m, rng.choice([arr([('type', hx('object'))]), arr([]), hx('bad'), None])]
        if m == 'setOutputMediaOrientation':
            return [m, rng.choice([or_enum('square'), or_enum('landscape'), or_enum('portrait'), mod_enum('text'), hx('square'), None])]
        if m == 'setOutputMediaAspectRatio':
            return [m, rng.choice([hx('16:9'), hx('1:1'), hx('4:4'), hx('04:4'), hx('3:4'), hx('10:2'), hx('2:10'), hx('16:9\n'), hx('bad'), hx('16:'), hx(':9'), hx('16:9:1'), 5, None, seq([])])]
        if m == 'setOutputSpeechVoice':
            return [m, rng.choice([hx('alloy'), hx(''), 5, None, seq([])])]
        if m == 'setCustomOption':
            return [m, rng.choice([hx('k1'), hx('k2'), hx(''), 5, None, seq([])]), rng.choice([hx('v'), 1, True, None, arr([('a', 1)])])]
        if m == 'setCustomOptions':
            return [m, rng.choice([arr([('a', 1), ('b', hx('x'))]), arr([]), hx('bad'), None])]
        return [m]

    ops = []
    if method == 'validateMediaOrientationAspectRatioCompatibility':
        if rng.random() < .8:
            ops.append(['setOutputMediaOrientation', rng.choice([or_enum('square'), or_enum('landscape'), or_enum('portrait')])])
        if rng.random() < .8:
            ops.append(['setOutputMediaAspectRatio', rng.choice([hx('1:1'), hx('4:4'), hx('04:4'), hx('16:9'), hx('9:16'), hx('10:2'), hx('2:10')])])
        ops.append(['validateMediaOrientationAspectRatioCompatibility'])
        return {'ai_model_config': 1, 'ops': ops}
    if method in ('setOutputMediaOrientation', 'setOutputMediaAspectRatio'):
        if rng.random() < .55:
            other = 'setOutputMediaAspectRatio' if method == 'setOutputMediaOrientation' else 'setOutputMediaOrientation'
            ops.append(sample_setter(other))
        ops.append(sample_setter(method))
        ops.append(['toArray'])
        return {'ai_model_config': 1, 'ops': ops}
    if method == 'setOutputSchema':
        if rng.random() < .4:
            ops.append(['setOutputMimeType', hx('text/plain')])
        ops.append(sample_setter(method))
        ops.append(['getOutputMimeType'])
        ops.append(['getOutputSchema'])
        return {'ai_model_config': 1, 'ops': ops}
    if method in ('toArray', '__clone'):
        for s_m in rng.sample([
            'setOutputModalities', 'setSystemInstruction', 'setCandidateCount', 'setMaxTokens',
            'setTemperature', 'setTopP', 'setTopK', 'setStopSequences', 'setPresencePenalty',
            'setFrequencyPenalty', 'setLogprobs', 'setTopLogprobs', 'setFunctionDeclarations',
            'setWebSearch', 'setOutputFileType', 'setOutputMimeType', 'setOutputSchema',
            'setOutputMediaOrientation', 'setOutputSpeechVoice', 'setCustomOptions',
        ], rng.randint(0, 6)):
            ops.append(sample_setter(s_m))
        ops.append([method])
        if method == 'toArray':
            ops.append(['jsonSerialize'])
        return {'ai_model_config': 1, 'ops': ops}
    if method.startswith('get'):
        setter = 'set' + method[3:]
        if rng.random() < .7:
            ops.append(sample_setter(setter))
        ops.append([method])
        return {'ai_model_config': 1, 'ops': ops}
    ops.append(sample_setter(method))
    getter = 'get' + method[3:] if method != 'setCustomOption' else 'getCustomOptions'
    ops.append([getter])
    return {'ai_model_config': 1, 'ops': ops}


def programs_for(function):
    rng = random.Random(f'requests-{function}')
    if function.split('::')[0] in FLV_CLASSES:
        return [flv_program(rng, function) for _ in range(COUNTS[function])]
    if function in PCLZIP_FUNCS:
        return [pclzip_program(rng, function) for _ in range(COUNTS[function])]
    if function.startswith('getID3::'):
        return [getid3_format_program(rng, function) for _ in range(COUNTS[function])]
    if function.split('::')[0] in ('getid3_id3v2', 'getid3_mp3', 'getid3_matroska', 'getid3_riff', 'getid3_asf', 'getid3_quicktime'):
        return [getid3_module_program2(rng, function) for _ in range(COUNTS[function])]
    if function.split('::')[0] in GETID3_MODULES:
        return [getid3_module_program(rng, function) for _ in range(COUNTS[function])]
    if function in MAIL_EXTRA:
        return [mail_extra_program(rng, function) for _ in range(COUNTS[function])]
    cls, method = function.rsplit('::', 1)
    cls = cls.split('\\', 2)[2] if cls.startswith('WpOrg') else cls.split('\\')[-1]
    n = COUNTS[function]
    if function.startswith(AI_NS):
        full_cls = function.rsplit('::', 1)[0]
        if full_cls.endswith('TokenLimitReachedException'):
            return [ai_tok_exc_program(rng) for _ in range(n)]
        if full_cls.endswith(('AbstractEnum', 'HttpMethodEnum', 'RequestAuthenticationMethod', 'OptionEnum')):
            return [ai_enum_program(rng, full_cls, method) for _ in range(n)]
        if full_cls.endswith('ValueObjects\\MimeType'):
            return [ai_mime_program(rng, method) for _ in range(n)]
        if full_cls.endswith('Files\\DTO\\File'):
            return [ai_file_program(rng, method) for _ in range(n)]
        if full_cls.endswith('Models\\DTO\\ModelConfig'):
            return [ai_model_config_program(rng, method) for _ in range(n)]
        if full_cls in ai_http_corpus.SHORT:
            return [ai_http_corpus.program(rng, full_cls, method) for _ in range(n)]
        return [ai_dto_program(rng, full_cls, method) for _ in range(n)]
    if function.rsplit('::', 1)[0] in ai_http_corpus.SHORT:
        return [ai_http_corpus.program(rng, function.rsplit('::', 1)[0], method) for _ in range(n)]
    if function.startswith(SP_ENCLOSURE_CLASS + '::'):
        return [sp_enclosure_program(rng, method) for _ in range(n)]
    if function.startswith(PSR7_NS):
        sub = function[len(PSR7_NS):].split('::')[0]
        if sub in PSR7_CLASSES:
            return [psr7_program(rng, function) for _ in range(n)]
        if sub == 'ServerRequest':
            return [psr7_server_program(rng, method) for _ in range(n)]
        if sub in ('Stream', 'StreamTrait'):
            return [psr7_stream_program(rng, method) for _ in range(n)]
        if sub == 'UploadedFile':
            return [psr7_upload_program(rng, method) for _ in range(n)]
        if sub == 'Factory\\Psr17Factory':
            return [psr7_factory_program(rng, method) for _ in range(n)]
    if function.startswith(URI_CLASS + '::'):
        return [uri_program(rng, function) for _ in range(n)]
    if function.startswith('IXR_Message::'):
        return [ixrmsg_program(rng, function.split('::')[1]) for _ in range(n)]
    for _ic in IXR_CLASSES:
        if function.startswith(f'{_ic}::'):
            return [ixr_program(rng, function) for _ in range(n)]
    for _vc in VALUE_CLASSES:
        if function.startswith(f'SimplePie\\{_vc}::'):
            return [valueobj_program(rng, function) for _ in range(n)]
    for _cls, (_path, _kind, _methods) in SP_OBJ.items():
        if function.startswith(_cls + '::'):
            maker = {'xmldecl': xmldecl_program, 'httpparser': httpparser_program, 'gzdecode': gzdecode_program, 'sniffer': sniffer_program}[_kind]
            return [maker(rng, method) for _ in range(n)]
    if cls in ('Ipv6', 'IPv6'):
        items = mixed(rng, IPV6, n)
        return [{'args': [item]} for item in items]
    if cls == 'Utility\\InputValidator':
        pool = [hx(k) for k in KEYS] + [0, 1, -7, None, True, 1.5, seq([]), arr([('a', 1)]), obj('plain'), obj('stringable'),
                                         obj('arrayaccess'), obj('traversable'), obj('curlhandle'), hx('abc')]
        return [{'args': [pool[i % len(pool)]]} for i in range(n)]
    if cls == 'PHPMailer' and function.split('::')[1] in MAILER_METHODS:
        return [mailer_program(rng, function) for _ in range(n)]
    if cls == 'PHPMailer' and function.split('::')[1] in ('utf8CharBoundary', 'wrapText', 'base64EncodeWrapMB', 'encodeHeader', 'addrFormat', 'addrAppend', 'DKIM_QP', 'DKIM_HeaderC', 'DKIM_BodyC'):
        return [phpmailer_program2(rng, function) for _ in range(n)]
    if cls == 'PHPMailer':
        return [phpmailer_program(rng, function) for _ in range(n)]
    if cls == 'getid3_lib':
        return [getid3_program(rng, function) for _ in range(n)]
    if cls == 'Misc':
        return [misc_program(rng, function) for _ in range(n)]
    if cls == 'Utility\\FilteredIterator':
        return [filtered_program(rng, function) for _ in range(n)]
    if cls == 'Session':
        return [session_program(rng, function) for _ in range(n)]
    if cls == 'Requests':
        return [static_program(rng, function) for _ in range(n)]
    if cls == 'Cookie\\Jar':
        return [jar_program(rng, function) for _ in range(n)]
    if cls == 'Cookie':
        return [cookie_program(rng, function) for _ in range(n)]
    if cls in ('Exception', 'Exception\\Http', 'Exception\\Http\\StatusUnknown', 'Exception\\Transport\\Curl', 'Exception\\InvalidArgument', 'Exception\\ArgumentCount', 'Response'):
        return [misc_program(rng, function) for _ in range(n)]
    if cls in ('Hooks', 'Auth\\Basic', 'Proxy\\Http'):
        return [obj_program(rng, function) for _ in range(n)]
    if cls == 'IdnaEncoder':
        if method in ('encode', 'to_ascii', 'is_ascii', 'nameprep', 'utf8_to_codepoints', 'punycode_encode'):
            out = []
            for i in range(n):
                if method == 'encode' and i % 15 == 4:
                    out.append({'args': [rng.choice(NON_STRINGS + [obj('stringable')])]})
                elif i < len(UTF8):
                    out.append({'args': [hx(UTF8[i])]})
                else:
                    out.append({'args': [hx(rng.choice(UTF8) + rng.choice(['', '.', 'x', 'ü']) + rng.choice(UTF8))]})
            return out
        if method == 'digit_to_char':
            pool = list(range(-3, 40)) + [100, -100]
            return [{'args': [pool[i % len(pool)]]} for i in range(n)]
        if method == 'adapt':
            return [{'args': [rng.choice([0, 1, 5, 100, 700, 1400, 5000, 100000, 123456789, 38, 455, 456, 2**31]), rng.choice([0, 1, 2, 3, 5, 10, 100]), rng.choice([True, False])]} for _ in range(n)]
    if cls == 'Iri':
        return [iri_program(rng, function) for _ in range(n)]
    if cls == 'IRI':
        return [dict(iri_program(rng, function), sp=True) for _ in range(n)]
    if cls == 'Utility\\CaseInsensitiveDictionary':
        return [dict_program(rng, function, False) for _ in range(n)]
    if cls == 'Response\\Headers':
        return [dict_program(rng, function, True) for _ in range(n)]
    if cls == 'Ssl' and method == 'verify_reference_name':
        return [{'args': [hx(REFERENCES[i % len(REFERENCES)])]} if i % 11 != 3 else {'args': [rng.choice(NON_STRINGS + [obj('stringable')])]} for i in range(n)]
    if cls == 'Ssl' and method == 'match_domain':
        out = []
        for i in range(n):
            if i % 13 == 5:
                out.append({'args': [rng.choice(NON_STRINGS + [obj('stringable')]), hx(rng.choice(REFERENCES))]})
            elif i % 13 == 6:
                out.append({'args': [hx(rng.choice(HOSTS)), rng.choice(NON_STRINGS + [obj('stringable')])]})
            else:
                out.append({'args': [hx(rng.choice(HOSTS)), hx(rng.choice(REFERENCES))]})
        return out
    if cls == 'Ssl' and method == 'verify_certificate':
        out = []
        for i in range(n):
            host = hx(rng.choice(HOSTS))
            if i % 17 == 4:
                out.append({'args': [rng.choice(NON_STRINGS + [obj('stringable')]), cert(hx(rng.choice(ALTNAMES)))]})
                continue
            if i % 17 == 5:
                out.append({'args': [host, rng.choice([None, True, 5, 1.5, hx('str'), obj('plain')])]})
                continue
            alt = hx(rng.choice(ALTNAMES)) if rng.random() < .7 else None
            cn = hx(rng.choice(CNS)) if rng.random() < .7 else None
            out.append({'args': [host, cert(alt, cn, rng.choice([None, None, 'empty-ext', 'empty-subject']))]})
        return out
    if cls == 'Port':
        pool = [hx(t) for t in PORT_TYPES] + NON_STRINGS
        return [{'args': [pool[i % len(pool)]]} for i in range(n)]
    raise KeyError(function)
