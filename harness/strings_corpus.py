"""Inputs for the formatting.php string helpers; results come from pinned PHP."""
import random

SOURCE = 'wp-includes/formatting.php'
COUNTS = {
    'trailingslashit': 256, 'untrailingslashit': 256, 'backslashit': 256, 'zeroise': 256,
    'sanitize_hex_color': 256, 'sanitize_hex_color_no_hash': 256, 'maybe_hash_hex_color': 256,
    'tag_escape': 256, 'sanitize_mime_type': 256, 'sanitize_locale_name': 256, 'seems_utf8': 512,
    'wp_basename': 512, 'url_shorten': 256, 'convert_invalid_entities': 256,
    'remove_accents': 768, 'utf8_uri_encode': 512,
    'wp_kses_hair_parse': 512, 'wp_kses_attr_parse': 512, 'wp_kses_one_attr': 768, 'wp_kses_uri_attributes': 6,
    '_split_str_by_whitespace': 512, 'normalize_whitespace': 384, 'wp_make_link_relative': 512,
    'sanitize_sql_orderby': 768, 'wp_html_excerpt': 768, 'sanitize_key': 256, 'links_add_target': 768,
    'htmlentities2': 512, 'esc_textarea': 384, 'get_url_in_content': 512,
    'esc_xml': 512, 'wp_rel_callback': 768, 'wp_rel_nofollow_callback': 256, 'wp_rel_nofollow': 512, 'wp_rel_ugc': 512,
    'esc_js': 768, 'wp_specialchars_decode': 768,
    'wp_slash': 512, 'wp_unslash': 512, 'stripslashes_deep': 384, 'stripslashes_from_strings_only': 384,
    'urlencode_deep': 384, 'rawurlencode_deep': 384, 'urldecode_deep': 384, 'map_deep': 512,
    'WP_Http::make_absolute_url': 768, 'links_add_base_url': 768, '_links_add_base': 512,
    'wp_parse_str': 768, 'sanitize_title_for_query': 512,
    'balanceTags': 512, 'human_time_diff': 512, 'wp_targeted_link_rel_callback': 512,
    'wp_targeted_link_rel': 512, 'sanitize_trackback_urls': 512,
    'iso8601_timezone_to_offset': 256, 'iso8601_to_datetime': 512,
    'format_to_edit': 512, 'format_for_editor': 512, 'wp_pre_kses_less_than_callback': 384,
    '_wp_iso_convert': 256, 'wp_iso_descrambler': 512, '_wp_emoji_list': 4,
    'wp_encode_emoji': 512, 'wp_staticize_emoji': 512, 'wp_staticize_emoji_for_email': 512,
    'get_gmt_from_date': 512, 'get_date_from_gmt': 512,
    'wp_sprintf': 512, 'wp_sprintf_l': 256, 'sanitize_file_name': 512, 'esc_sql': 512,
    'wp_init_targeted_link_rel_filters': 1, 'wp_remove_targeted_link_rel_filters': 1,
    'wp_pre_kses_block_attributes': 256,
    'wp_kses_version': 1, 'wp_kses_stripslashes': 256, 'wp_kses_html_error': 256,
    'wp_kses_array_lc': 256, '_wp_add_global_attributes': 128,
    '_wp_kses_decode_entities_chr': 256, '_wp_kses_decode_entities_chr_hexdec': 256,
    'wp_kses_named_entities': 256, 'wp_kses_xml_named_entities': 256,
    'wp_kses_normalize_entities2': 256, 'wp_kses_normalize_entities3': 256,
    '_wp_kses_allow_note_mention_span': 128, '_wp_kses_sanitize_note_mention_classes': 256,
    '_wp_kses_restricts_attribute_values': 128, '_wp_kses_directive_binds_value_restricted_attribute': 256,
    '_wp_kses_allow_pdf_objects': 128, 'wp_kses_check_attr_val': 512,
    'safecss_filter_attr': 512, 'wp_kses_allowed_html': 128, 'wp_kses_hook': 128,
    'wp_kses_attr_check': 512, 'wp_kses_attr': 512,
    'wp_kses_split2': 512, '_wp_kses_split_callback': 256, 'wp_kses_split': 512,
    'wp_kses': 512, 'wp_kses_post': 512, 'wp_kses_post_deep': 256,
    'wp_filter_kses': 256, 'wp_filter_post_kses': 256, 'wp_filter_nohtml_kses': 256,
    'kses_init_filters': 2, 'kses_remove_filters': 2, 'kses_init': 2,
    'antispambot': 256,
}
DEEP = {'wp_slash', 'wp_unslash', 'stripslashes_deep', 'stripslashes_from_strings_only', 'urlencode_deep',
        'rawurlencode_deep', 'urldecode_deep', 'map_deep'}
KSES = {'wp_kses_hair_parse', 'wp_kses_attr_parse', 'wp_kses_one_attr', 'wp_kses_uri_attributes',
        'wp_kses_version', 'wp_kses_stripslashes', 'wp_kses_html_error', 'wp_kses_array_lc',
        '_wp_add_global_attributes', '_wp_kses_decode_entities_chr', '_wp_kses_decode_entities_chr_hexdec',
        'wp_kses_named_entities', 'wp_kses_xml_named_entities', 'wp_kses_normalize_entities2',
        'wp_kses_normalize_entities3', '_wp_kses_allow_note_mention_span', '_wp_kses_sanitize_note_mention_classes',
        '_wp_kses_restricts_attribute_values', '_wp_kses_directive_binds_value_restricted_attribute',
        '_wp_kses_allow_pdf_objects', 'wp_kses_check_attr_val', 'safecss_filter_attr',
        'wp_kses_allowed_html', 'wp_kses_hook', 'wp_kses_attr_check', 'wp_kses_attr',
        'wp_kses_split2', '_wp_kses_split_callback', 'wp_kses_split', 'wp_kses',
        'wp_kses_post', 'wp_kses_post_deep', 'wp_filter_kses', 'wp_filter_post_kses',
        'wp_filter_nohtml_kses', 'kses_init_filters', 'kses_remove_filters', 'kses_init'}
FUNCTIONS = {name: ('wp-includes/kses.php' if name in KSES else
                    'wp-includes/class-wp-http.php' if name == 'WP_Http::make_absolute_url' else SOURCE, count)
             for name, count in COUNTS.items()}

PATH = ['/', '\\', '//', '\\/', 'a', 'dir', 'file.jpg', '.', '..', ' ', '+', '%2F', '%5C', '%20', 'é', '日本',
        '\n', '\0', 'x.php', '.jpg', '?q=1', '#f', 'C:', '~']
LETTERS = ['a', 'Z', '0', '7', '9', '.', ' ', '\\', '\n', '\t', '\x01', '\x7f', 'é', '"', "'", '$', '{', 'n', 'x']
HEX = ['#', '##', 'fff', 'FFF', 'abc', 'a1B2c3', '0', '000', 'ffff', 'g', 'G', ' ', '\n', '\r', '-', '12', '3',
       'abcdef', 'ABCDEF0', 'é']
TAGS = ['div', 'DiV', 'h1', 'my-el', 'x:y', '_', '<', '>', ' ', 'é', '\0', 'script', '/', '"', 'A', '9', '-', ':']
MIME = ['image/jpeg', 'TEXT/HTML', '; charset=utf-8', 'application/vnd.ms-excel', '+xml', '*', '/', '.', ' ',
        'é', '"', '<', '\n', 'x-', '%', '_', '=', ',']
LOCALE = ['en_US', 'de-DE', 'pt_BR', '.formal', '../', 'x', ' ', 'é', '\0', '@', 'ja', '_', '-', '%2F', 'ZH']
URL = ['https://', 'http://', 'www.', 'example.com', '/', '\\', 'path', '?q=1', '#x', 'HTTPS://', 'ftp://',
       'wwww.', 'a', 'é', ' ', 'http:/', 'httpS://']
ENTITY = ['&#128;', '&#129;', '&#130;', '&#141;', '&#150;', '&#159;', '&#160;', '&#127;', '&#1', '&#12', '&#100;',
          '&#1500;', '&#13;', '&#140;', '&#15', 'x', ' ', '&', ';', '#', '&#x80;', '&#0128;']

ACCENTS = ['a', 'Z', ' ', '-', 'l', 'l·l', '·', 'é', 'e\u0301', 'A\u030a', 'o\u0308', 'Ä', 'ä', 'Ö', 'ö', 'Ü', 'ü',
           'ß', 'ẞ', 'Æ', 'æ', 'Ø', 'ø', 'Å', 'å', 'Đ', 'đ', 'Ł', 'ŉ', 'ſ', 'Ǎ', 'ǜ', 'Ə', 'ș', 'Ț', 'ạ', 'Ỹ', 'ự',
           '€', '£', '¥', '©', 'ª', 'º', 'Þ', 'ð', 'Œ', 'ĳ', 'ﬁ', 'Ω', 'Я', '日', '😀', '\u0301', 'ǅ', 'Ĳ']
LATIN1 = [b'\x80', b'\x83', b'\x8a', b'\x8c', b'\x9c', b'\x9f', b'\xa2', b'\xb5', b'\xc0', b'\xc6', b'\xc7',
          b'\xd0', b'\xd7', b'\xdf', b'\xe9', b'\xf0', b'\xf7', b'\xfe', b'\xff', b'\xa0', b'a', b' ', b'\xed\xa0\x80']
LOCALES = ['en_US', 'de_DE', 'de_CH_informal', 'de', 'deu', 'da_DK', 'da', 'ca', 'ca_ES', 'sr_RS', 'bs_BA', 'fr_FR',
           'd', 'DE_de']
URI = [b'a', b'Z', b'0', b' ', b'-', b'_', b'.', b'~', b'%', b'/', b'?', b'&', b'+', b'"', b'\x7f', b'\x00',
       'é'.encode(), '€'.encode(), '😀'.encode(), '日'.encode(), b'\x80', b'\xbf', b'\xc3', b'\xe2\x82', b'\xf0\x9f',
       b'\xff', b'\xf8']
ATTR = ['a', 'href', 'HREF', 'src', 'title', 'class', 'style', 'data-x', 'data-', 'data-wp-bind--value', 'id', 'x:y',
        '_n', '9', '-a', 'on', 'onclick', 'width', 'alt', 'target', 'rel', 'dir', 'lang', '[[x]]', '[x]', '[', ']',
        '=', ' = ', ' ', '  ', '\t', '\n', '"', "'", '"v"', "'v'", '"a b"', 'v', 'javascript:x', '"http://e.com/"',
        '"javascript:alert(1)"', '<', '>', '&', '&amp;', '/', '\0', 'é', '"color:red"', '"rtl"', '"_blank"', '"100"',
        '"[x]"', '0']
ELEMENTS = ['a', 'A', 'img', 'div', 'span', 'p', 'abbr', 'script', 'foo', 'input', 'td', 'ol', '', 'object']
URIS = [None, None, [], ['href'], ['href', 'title', 'data-x'], {'k': 'src'}]

WORDS = ['a', 'word', 'longerword', 'é', '日本語', ' ', ' ', '  ', '\t', '\n', '\r', '\r\n', '\x0b', '\x0c', '0', '-',
         'x' * 12, '\0']
LINKS = ['http://', 'https://', 'HTTPS://', 'Http://', '//', '/', '///', 'http:/', 'ftp://', 'http:', 'example.com',
         'a.b:8080', '/path', '/', 'x', '?q=1', '#f', '\n', ' ', 'é', '@', 'user:pw@']
ORDER = ['post_date', 'ID', '`post_title`', '`x`', '``', '`a b`', 'menu_order', 'a1_b', ' ', '  ', '\t', '\n', '\x0b',
         ',', ', ', ' ,', 'ASC', 'DESC', 'asc', 'desc', ' ASC', ' DESC', ' desc', 'ASCX', 'RAND()', 'rand( )', 'RAND(',
         ')', '(', ';', '-', '.', 'é', '`', 'x', 'p.post_date', '1']
EXCERPT = ['a', 'Hello', ' ', '  ', '\n', '\t', '\r', '&', '&amp;', '&amp', '&#8217;', '&#x2014', '&nbsp', ';', 'é',
           '日本', '😀', '<b>', '</b>', '<br />', '<p>', '<script>x</script>', '<style>y</style>', '<!-- c -->', 'x' * 7,
           b'\x80', b'\xc3', b'\xe2\x82', b'\xf5', '<', '>', '0']
KEY = ['abc', 'ABC', 'a_b', 'a-b', 'a b', '9', 'é', '.', '/', '\0', 'Key', '$', '[]', ':', '~', 'Ä']
TAGGED = ['<a>', '<A>', '<a href="x">', "<a href='x'>", '<a target="_self">', "<a target='t'>", '<a TARGET="x">',
          ' target="y"', '<a\ttarget="z">', '<a target="a\nb">', '<abbr>', '<area shape="r">', '<a', '<a ', '>', '</a>',
          '<a\nhref="x">', '<img src="i">', '<IMG>', '<b>', 'text', ' ', '<>', '< >', '<a target=x>', '<a  target="q">',
          '<span class="a">', '<a target="1" target="2">', '"', "'", '\n', '<a href="x" target=\'y">']
TARGETS = [None, None, '_self', '_top', '', 'a"b', '<x>', '&amp;', 'é', 'new window']
ENTITY = ['&', '&amp;', '&amp', '&#39;', '&#039;', '&#1234;', '&#x27;', '&nbsp;', '&a1;', '&ab_;', '&abcdef;', '&abcdefgh;',
          '&_x;', '&é;', '#12;', '; ', '<', '>', '"', "'", 'a', ' ', 'é', '©', '€', '—', '😀', '\u00a0', '\u2329', 'ÿ', 'Ω',
          b'\xc3', b'\xa9', b'\xe2\x82', b'\xff', '\0', '&&', '9', 'Z']
ANCHORS = ['<a href="http://x.test/">', '<A HREF=\'/p?q=1&amp;r=2\'>', '<a href="">', '<a href>', '<a name="n">', '<a>',
           '</a>', '<abbr href="http://abbr.test">', '<a href=javascript:alert(1)>', '<a href="  //h.test/a b">',
           '<a href="ftp://f.test">', '<a href="mailto:x@y.test">', '<a\nhref="http://nl.test">', '<a href="&quot;x">',
           '<!-- <a href="http://c.test"> -->', '<script><a href="http://s.test"></script>', '<textarea><a href="t"></textarea>',
           '<a href="é">', '<a href="http://x.test/%zz[]">', 'text', ' ', '0', '<b>', '<a href="1" href="2">', '<a',
           '<a href="http://x.test', '<img src="i">', '<a href="#frag">', '<a href="?q">']
XML = ['<![CDATA[', ']]>', '<![CDATA[x]]>', '<![CDATA[<b>&amp;</b>]]>', '<![cdata[', ']]', '<', '>', '&', '&amp;',
       '&nbsp;', '&#39;', '&#x27;', '&apos;', '&bogus;', '"', "'", 'text', ' ', '\n', 'é', '\u00a0', b'\xc3', b'\xff', '\0',
       '<![CDATA[\n]]>', '<![CDATA[]]>']
REL_ATTRS = ['href="http://internal.test/x"', 'href="https://INTERNAL.test"', 'href="http://ext.test/"', 'rel="external"',
             'rel="nofollow"', 'rel=" a  b "', 'rel="ugc nofollow"', 'rel=""', "title=\"x'y\"", 'checked', 'data-x=1',
             'HREF="http://sub.internal.test"', 'href="javascript:alert(1)"', 'href="//internal.test/"',
             'href="mailto:a@internal.test"', 'href="ftp://internal.test"', "href='http://internal.test'", '9="n"',
             'rel="0"', 'href="http://internal.test:8080/"', 'href="http://user@internal.test/"', 'href="&amp;x"',
             'title="é"', 'rel', 'x=<y>', 'REL="Sponsored"', 'href="http://other.test"', 'rel="nofollow nofollow"',
             'href="http://internal.test" href="http://ext.test"', 'class="a&b"', 'href=http://ext.test/a?b=1&c=2']
REL_VALUES = ['nofollow', 'nofollow ugc', 'ugc', '', 'sponsored  nofollow', '0', 'a"b', ' nofollow ', 'nofollownofollow']
REL_TEXT = ['<a ', '<A ', '>', ' ', '\\', "\\'", '\\"', '"', 'text', '\n', '<a>', '</a>', '<abbr ', '<a\t', 'é']
TAG_LISTS = [None, None, ['a'], ['A'], ['a', 'img'], ['img', 'a'], ['abbr', 'a'], ['a', 'abbr'], ['span'], [], ['b', 'B']]

NAMES = ['href', 'Title', 'data-x', 'x:y', '_n', 'a.b', '[[x]]', '[x]', '[[x y]]', '[x', '9a', '-a', 'é', 'checked']
VALUES = ['"v"', "'v'", 'v', '""', "''", '"a b"', "'a\"b'", '"a\'b"', 'v"', "v'", '"', '[x]', '"\n"', 'a=b', '=',
          '"<b>"', 'é']

JS = ['a', ' ', '"', "'", '\\', '\\0', '\\n', '\r', '\n', '\r\n', '&', '&amp;', '&#39;', '&#039;', '&#x27;',
      '&#X0027;', '&#39', '&#x27', '&#3', '&#x2', '&#0039;;', '&#x039;', '<', '>', 'é', b'\xff', b'\xc3', '&quot;',
      '&#34;', '\0', '</script>', '&lt;', '&#8217;', '&nbsp;', '&bogus;', 'x']
DECODE = ['a', ' ', '&', ';', '#', '&amp;', '&AMP;', '&lt;', '&gt;', '&quot;', '&#039;', '&#39;', '&#0039;', '&#x27;',
          '&#X27;', '&#x0027;', '&#034;', '&#34;', '&#x22;', '&#X0022;', '&#060;', '&#60;', '&#00060;', '&#062;',
          '&#62;', '&#038;', '&#38;', '&#x26;', '&#X026;', '&#0;', '&#039', '&#x;', '&nbsp;', '&amp;lt;', '<', '"',
          "'", 'é', b'\xff']
QUOTE_STYLES = [None, None, 0, 2, 3, 'single', 'double', '', '0', 1, 'x', 8, True, False, 'SINGLE', '2']


def mixed(rng, items, most):
    return b''.join(x if isinstance(x, bytes) else x.encode()
                    for x in (rng.choice(items) for _ in range(rng.randrange(0, most))))


def hair(rng):
    """Mostly well-formed attribute strings, with an occasional malformed piece."""
    names = NAMES if rng.random() < .3 else NAMES[:9] + NAMES[13:]
    values = VALUES if rng.random() < .3 else ['"v"', "'v'", 'v', '""', "''", '"a b"', "'a\"b'", '"a\'b"',
                                                '"\n"', 'a=b', '"<b>"', 'é', '[x]']
    out = rng.choice(['', '', '', '', ' ', '\n'])
    for _ in range(rng.randrange(0, 5)):
        out += rng.choice(names)
        if rng.random() < .7:
            out += rng.choice(['=', ' =', '= ', ' = ', '=\t']) + rng.choice(values)
        out += rng.choice([' ', ' ', '', '\n', '  ', '\t'] if rng.random() < .2 else [' ', '\n', '  ', '\t'])
    return out.encode()


SLASHED = ['a', 'é', ' ', '\\', '\\\\', "\\'", '\\"', '\\0', '\\x', "'", '"', '\0', '%', '%20', '%2', '%zz', '+',
           '%E9', '%C3%A9', '%00', '~', '-', '_', '.', '/', '?', '&', '=', '#', '日']
FLOATS = [0.0, -0.0, 1.5, -2.25, 0.1, 1e20, 1e-5, 123456789012345.0, 3.0, 1 / 3]
DEEP_KEYS = [0, 1, 2, 5, -1, 'a', 'key', "k'", 'k\\', '', ' ', 'é', '%41', '01', 'x y']

ABS_BASES = [
    'http://example.com/dir/page.html', 'https://example.com:8080/a/b/c?old=1#old', 'http://example.com',
    'http://example.com/', 'http://example.com/0', 'https://user:pass@h.test/x/y/', 'http://example.com/a/b/c/',
    '0', '', 'http:///', 'example.com/foo', '/just/a/path', 'foo', 'ftp://files.test:21/pub/dir/',
]
ABS_REL_WHOLE = [
    'a/b', '/a/b', '//cdn.example.com/x.js', '//cdn.example.com:8443/x.js?a=1#h', '?q=1', '#frag', '', '0', '?0', '#0',
    'http:///', '../x', '../../x', '../../../x', '.../x', 'a/../../b', './../x', '../x/../y', 'http://other.com/x',
    'https://other.com:443/p?q=1#f', 'mailto:a@b', '///a/b', '?a=1&b=2#sec', '/a/../b', 'a/./b', '/../../z',
    '0/a', 'a/0', '//host', '//host:99999/x',
]
ABS_REL = ['/', '../', './', '.../', 'a', 'b', '0', '?q=1', '?0', '#f', '#0', '//cdn.test', ':8080', 'http://', 'x.html', '']
LINK_URLS = [
    'a/b', '/a/b', '../up.png', '../../x', 'http://ext.test/p', 'https://ext.test/q?a=1', 'HTTP://EXT.TEST/x',
    'mailto:a@b.test', 'ftp://f.test/x', 'javascript:alert(1)', 'custom_proto:foo', 'a_b:bar', '012345678901234567890:long',
    '//cdn.test/img.jpg', '?page=2', '#top', '0', 'a\nb', 'http:///', 'irc://c.test', 'tel:+1234',
]
PARSE_STR_PAIRS = [
    b'a=1', b'b=2', b'a=3', b'a[]=1', b'a[]=2', b'a[b]=1', b'a[b][c]=2', b'a[0]=x', b'a[-5]=x', b'a[01]=y',
    b'a[ ]=1', b'a[\t]=1', b'a[  ]=1', b'a[b.c]=1', b'a[b c]=1', b'a[b.c=1', b'a[b c=1', b'a[b[c=1', b'a[b[c]=1',
    b'a[b]c=1', b'a[b][c.d=1', b'[a]=1', b'[a=1', b' a =1', b'  a=1', b'a.b=1', b'a+b=1', b'foo', b'=1', b'',
    b'a=1%002', b'a%00b=1', b'a[b%00c]=1', b'a\x00b=1', b'a[9223372036854775807]=x', b'k=%C3%A9+%2F',
    b'0=z', b'-1=neg', b'a[b][]=1', b'a[b]d[e]=1', b'deep' + b'[x]' * 65 + b'=1',
]
PARSE_STR_TOKENS = [b'a', b'b', b'0', b'=', b'&', b'[', b']', b'.', b' ', b'+', b'%20', b'%5B', b'%5D', b'%00',
                    b'\x00', b'\t', b'1', b'-1', 'é'.encode()]
SLUG_PARTS = [
    'Hello', 'World', ' ', '  ', '\t', '\n', '-', '--', '_', '.', '/', '%20', '%2F', '%zz', '%', '---41---', '%%41',
    '<b>', '</b>', '<i>x</i>', '&amp;', '&nbsp;', '&#8212;', '&mdash;', '&x;', 'Café', 'ÉCLAIR', 'Über', '日本語', '😀',
    'İ', 'Σ', 'ΑΣ', 'ẞ', 'ǅ', '\u2014', '\u2019', '\u00a0', '\u00d7', '%c2%a0', '%c3%97', 'a' * 30, '日' * 25,
    b'\xff', b'\xc3', b'\xed\xa0\x80', '0', '9', '@', '!',
]


def deep_value(rng, depth=0):
    """A PHP value in golden transport form: scalars, {'bytes'} strings and nested {'array'} lists."""
    kind = rng.random()
    if kind < .45 or depth >= 3:
        return {'bytes': pieces(rng, SLASHED, 6).hex()}
    if kind < .55:
        return rng.choice([0, 1, -7, 42, 1 << 40])
    if kind < .6:
        return rng.choice(FLOATS)
    if kind < .67:
        return rng.choice([True, False])
    if kind < .72:
        return None
    entries, used = [], set()
    for _ in range(rng.randrange(0, 5)):
        key = rng.choice(DEEP_KEYS)
        if key in used:
            continue
        used.add(key)
        entries.append([key if isinstance(key, int) else {'bytes': key.encode().hex()}, deep_value(rng, depth + 1)])
    return {'array': entries}


def pieces(rng, items, most):
    return ''.join(rng.choice(items) for _ in range(rng.randrange(0, most))).encode()


def utf8_bytes(rng):
    out = bytearray()
    for _ in range(rng.randrange(0, 8)):
        kind = rng.random()
        if kind < .3:
            out += rng.choice(['a', 'é', '€', '😀', '日']).encode()
        elif kind < .5:
            out.append(rng.choice([0x80, 0xbf, 0xc0, 0xc3, 0xe2, 0xed, 0xf0, 0xf4, 0xf8, 0xfc, 0xfd, 0xfe, 0xff]))
        else:
            lead = rng.choice([0xc2, 0xe0, 0xf0, 0xf8, 0xfc])
            width = {0xc2: 1, 0xe0: 2, 0xf0: 3, 0xf8: 4, 0xfc: 5}[lead]
            out.append(lead)
            out += bytes(rng.choice([0x80, 0xbf, 0x41]) for _ in range(rng.randrange(0, width + 1)))
    return bytes(out)


def programs(function):
    rng = random.Random(20261122 + list(COUNTS).index(function))
    out = []
    for _ in range(COUNTS[function]):
        if function in ('trailingslashit', 'untrailingslashit'):
            item = {'hex': pieces(rng, PATH, 6).hex()}
        elif function == 'backslashit':
            item = {'hex': pieces(rng, LETTERS, 8).hex()}
        elif function == 'zeroise':
            number = rng.choice([rng.randrange(-1000, 100000), pieces(rng, LETTERS + ['5', '-'], 5).hex()])
            item = {'number': number, 'threshold': rng.choice([-4, -1, 0, 1, 2, 3, 4, 6, 10])}
        elif function.endswith('hex_color') or function == 'sanitize_hex_color_no_hash':
            item = {'hex': pieces(rng, HEX, 4).hex()}
        elif function == 'seems_utf8':
            item = {'hex': utf8_bytes(rng).hex()}
        elif function == 'wp_basename':
            path = pieces(rng, PATH, 7)
            suffix = rng.choice([b'', b'.jpg', b'.php', b'g', b'%2F', b' x', path[-3:], path])
            item = {'hex': path.hex(), 'suffix': suffix.hex()}
        elif function == 'url_shorten':
            item = {'hex': pieces(rng, URL, 9).hex(), 'length': rng.choice([None, 0, 1, 2, 3, 4, 10, 20, 35])}
        elif function == 'convert_invalid_entities':
            item = {'hex': pieces(rng, ENTITY, 8).hex()}
        elif function == 'remove_accents':
            if rng.random() < .2:
                text = b''.join(rng.choice(LATIN1) for _ in range(rng.randrange(0, 8)))
            else:
                text = pieces(rng, ACCENTS, 9)
            item = {'hex': text.hex(), 'locale': rng.choice(LOCALES)}
        elif function == 'utf8_uri_encode':
            text = b''.join(rng.choice(URI) for _ in range(rng.randrange(0, 9)))
            item = {'hex': text.hex(), 'length': rng.choice([0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 9, 12, -1]),
                    'ascii': rng.random() < .4}
        elif function == 'wp_kses_hair_parse':
            item = {'hex': (pieces(rng, ATTR, 10) if rng.random() < .3 else hair(rng)).hex()}
        elif function == 'wp_kses_attr_parse':
            front = rng.choice(['<'] * 6 + ['< ', '<\n', '', '</', '< / ', '<x', ' <'])
            name = rng.choice(['a', 'img', 'DIV', 'h1', 'a', 'img', 'my-el', '', '9', 'br '])
            back = rng.choice(['>'] * 6 + ['', '/>', ' />', ' / >', '>x', '>\n', '/', ' /'])
            attrs = pieces(rng, ATTR, 8) if rng.random() < .15 else hair(rng)
            item = {'hex': (front.encode() + name.encode() + rng.choice([b' ', b' ', b'']) + attrs + back.encode()).hex()}
        elif function == 'wp_kses_one_attr':
            if rng.random() < .6:
                name = rng.choice(['href', 'HREF', 'src', 'title', 'class', 'data-x', 'data-a_b', 'data-X', 'id',
                                   'onclick', 'width', 'target', 'dir', 'alt', 'rel', 'cite', 'x', '[x]', 'data-wp-bind--x'])
                value = rng.choice(['"v"', "'v'", 'v', '""', '"', "'a", '"javascript:alert(1)"', 'javascript:x',
                                    '"http://e.com/?a=1&b=2"', '"<b>"', '"a\'b"', '"rtl"', '"ltr"', '"x"', '"100"',
                                    '"é"', '"&amp;"', "'&quot;'", '"mailto:a@b"', '"#top"', '"\0x"', '"[y]"'])
                text = (rng.choice(['', ' ', '\n ', '\t']) + name + rng.choice(['=', ' = ', '=\n', '']) + value
                        + rng.choice(['', ' ', '\n', '  ']))
                text = text.encode()
            else:
                text = pieces(rng, ATTR, 6)
            element = rng.choice(ELEMENTS if rng.random() < .4 else ['a', 'A', 'img', 'blockquote', 'div'])
            item = {'hex': text.hex(), 'element': element.encode().hex()}
        elif function == '_split_str_by_whitespace':
            item = {'hex': pieces(rng, WORDS, 14).hex(), 'goal': rng.choice([0, 1, 2, 3, 5, 8, 10, 15, 20, 40, 1000])}
        elif function == 'normalize_whitespace':
            item = {'hex': pieces(rng, WORDS, 12).hex()}
        elif function == 'wp_make_link_relative':
            item = {'hex': pieces(rng, LINKS, 7).hex()}
        elif function == 'sanitize_sql_orderby':
            if rng.random() < .5:
                parts = []
                for _ in range(rng.randrange(1, 4)):
                    parts.append(rng.choice(ORDER[:8]) + rng.choice(['', '', ' ASC', ' DESC', ' desc', '  asc ', ' ASCX']))
                text = rng.choice(['', '', ' ', '\n']) + rng.choice([',', ', ', ' , ', ',,']).join(parts) + rng.choice(
                    ['', '', ' ', '\n', ',', '\n\n'])
                item = {'hex': text.encode().hex()}
            else:
                item = {'hex': pieces(rng, ORDER, 7).hex()}
        elif function == 'wp_html_excerpt':
            text = b''.join(x if isinstance(x, bytes) else x.encode()
                            for x in (rng.choice(EXCERPT) for _ in range(rng.randrange(0, 10))))
            item = {'hex': text.hex(), 'count': rng.choice([0, 1, 2, 3, 5, 8, 10, 20, 100, -1, -3])}
            more = rng.choice([None, None, '', '&hellip;', '...', ' [more]'])
            item['more'] = None if more is None else more.encode().hex()
        elif function == 'sanitize_key':
            item = {'hex': pieces(rng, KEY, 6).hex(),
                    'filter': rng.choice([None, None, None, '', 'filtered'.encode().hex()])}
        elif function == 'links_add_target':
            target = rng.choice(TARGETS)
            item = {'hex': pieces(rng, TAGGED, 7).hex(), 'target': None if target is None else target.encode().hex(),
                    'tags': rng.choice(TAG_LISTS)}
        elif function == 'htmlentities2':
            item = {'hex': b''.join(x if isinstance(x, bytes) else x.encode()
                                    for x in (rng.choice(ENTITY) for _ in range(rng.randrange(0, 9)))).hex()}
        elif function == 'esc_textarea':
            item = {'hex': b''.join(x if isinstance(x, bytes) else x.encode()
                                    for x in (rng.choice(ENTITY) for _ in range(rng.randrange(0, 8)))).hex(),
                    'filter': rng.choice([None, None, None, '', 'filtered'.encode().hex()])}
        elif function == 'get_url_in_content':
            item = {'hex': pieces(rng, ANCHORS, 5).hex()}
        elif function == 'esc_xml':
            item = {'hex': b''.join(x if isinstance(x, bytes) else x.encode()
                                    for x in (rng.choice(XML) for _ in range(rng.randrange(0, 9)))).hex(),
                    'filter': rng.choice([None, None, None, '', 'filtered'.encode().hex()])}
        elif function in ('wp_rel_callback', 'wp_rel_nofollow_callback'):
            inner = (rng.choice([' ', '  ', '\t']).join(rng.choice(REL_ATTRS) for _ in range(rng.randrange(1, 5)))
                     + rng.choice(['', '', ' ', '/']))
            item = {'hex': inner.encode().hex()}
            if function == 'wp_rel_callback':
                item['rel'] = rng.choice(REL_VALUES).encode().hex()
        elif function in ('wp_rel_nofollow', 'wp_rel_ugc'):
            text = ''
            for _ in range(rng.randrange(0, 6)):
                if rng.random() < .5:
                    text += rng.choice(REL_TEXT)
                else:
                    text += (rng.choice(['<a ', '<A ']) + ' '.join(rng.choice(REL_ATTRS)
                             for _ in range(rng.randrange(1, 4))) + rng.choice(['>', '>', ' >', '']))
            item = {'hex': text.encode().hex()}
        elif function == 'esc_js':
            item = {'hex': mixed(rng, JS, 9).hex(), 'filter': rng.choice([None, None, None, '', 'filtered'.encode().hex()])}
        elif function == 'wp_specialchars_decode':
            item = {'hex': mixed(rng, DECODE, 9).hex()}
            if (style := rng.choice(QUOTE_STYLES)) is not None:
                item['quote_style'] = style
        elif function in DEEP:
            item = {'value': deep_value(rng)}
            if function == 'map_deep':
                item['callback'] = rng.choice(['absint', 'rawurlencode', 'stripslashes_from_strings_only', 'wp_slash',
                                               'urldecode'])
        elif function == 'WP_Http::make_absolute_url':
            item = {'rel': mixed(rng, ABS_REL, 4).hex() if rng.random() < .45 else rng.choice(ABS_REL_WHOLE).encode().hex(),
                    'base': rng.choice(ABS_BASES).encode().hex()}
        elif function == '_links_add_base':
            item = {'attr': rng.choice(['href', 'HREF', 'src', 'SRC', 'action', 'data-src', '']).encode().hex(),
                    'quote': rng.choice(['"', "'"]).encode().hex(),
                    'url': (rng.choice(LINK_URLS) if rng.random() < .6 else mixed(rng, ABS_REL, 3).decode('latin1')).encode('latin1').hex(),
                    'base': rng.choice(ABS_BASES).encode().hex()}
        elif function == 'links_add_base_url':
            parts = []
            for _ in range(rng.randrange(0, 6)):
                if rng.random() < .35:
                    parts.append(rng.choice(['<a ', '<IMG ', '<form ', '>', '</a>', ' text ', '\n', '="bare"', 'href=""', "href='a\""]))
                else:
                    q = rng.choice(['"', "'"])
                    parts.append(f"{rng.choice(['href', 'HREF', 'src', 'SRC', 'action', 'cite', 'data-src'])}={q}{rng.choice(LINK_URLS)}{q}")
            item = {'hex': ''.join(parts).encode().hex(), 'base': rng.choice(ABS_BASES).encode().hex(),
                    'attrs': rng.choice([None, None, ['href'], ['src', 'href'], ['src', 'action', 'cite'], ['data-src'], []])}
        elif function == 'wp_parse_str':
            if rng.random() < .6:
                raw = b'&'.join(rng.choice(PARSE_STR_PAIRS) for _ in range(rng.randrange(0, 6)))
            else:
                raw = mixed(rng, PARSE_STR_TOKENS, 8)
            flt = rng.choice([None, None, None, {'array': []}, {'array': [[{'bytes': b'k'.hex()}, {'bytes': b'v'.hex()}]]}])
            item = {'hex': raw.hex(), 'filter': flt}
        elif function == 'sanitize_title_for_query':
            item = {'hex': mixed(rng, SLUG_PARTS, 10).hex(),
                    'filter': rng.choice([None, None, None, False, '', 'filtered-slug'.encode().hex()])}
        elif function == 'balanceTags':
            bt_tokens = ['<p>', '</p>', '<b>', '</b>', '<div>', '</div>', '<div/>', '<div />', '<span>', '</span>',
                         '<br>', '<br/>', '<br />', '<img src="a">', '<img src="a" />', '<hr>', '<input type="text">',
                         '<P>', '<DIV>', '<my-el>', '</my-el>', '<my-el/>', '<a href="x">', '</a>', '<li>', '</li>',
                         '<blockquote>', '</blockquote>', '< !-- c -->', '<!-- c -->', '<3', '<0>', 'text', ' ', '\n',
                         '<x:y>', '</x:y>', '<div class="a" >']
            item = {'hex': ''.join(rng.choice(bt_tokens) for _ in range(rng.randrange(0, 8))).encode().hex(),
                    'force': rng.choice([True, False, False]),
                    'option': rng.choice([0, 1, '1', '0', '2', ''])}
        elif function == 'human_time_diff':
            deltas = [0, 1, 2, 29, 30, 59, 60, 89, 90, 91, 119, 120, 3569, 3570, 3599, 3600, 5399, 5400,
                      86399, 86400, 129599, 129600, 604799, 604800, 907200, 2591999, 2592000, 3888000,
                      31535999, 31536000, 47304000, 63072000, 100000000]
            base = 1700000000
            delta = rng.choice(deltas) + rng.choice([0, 0, 0, rng.randrange(-5, 6)])
            sign = rng.choice([1, 1, -1])
            item = {'from': base, 'to': base + sign * max(0, delta),
                    'filter': rng.choice([None, None, None, '', 'custom diff'.encode().hex()])}
        elif function == 'wp_targeted_link_rel_callback':
            tlr_attrs = ['href="https://example.com"', "href='https://e.test/a?b=1&amp;c=2'",
                         'href=\\"https://example.com\\"', "href=\\'https://e.test\\'",
                         'target="_blank"', "target='_self'", 'target=\\"_blank\\"', "target=\\'_top\\'",
                         'TARGET="_blank"', 'data-target="1"', 'rel="nofollow"', 'rel="noopener"',
                         'rel="nofollow  ugc\tnoopener"', 'rel=""', 'rel=\\"external\\"',
                         'title="a & b"', 'class="btn"', 'checked', 'href="javascript:alert(1)"', 'target=blank']
            inner = rng.choice([' ', '  ', '\t']).join(rng.choice(tlr_attrs) for _ in range(rng.randrange(1, 5)))
            item = {'hex': inner.encode().hex(),
                    'filter': rng.choice([None, None, None, False, '', '0'.encode().hex(),
                                          'noopener noreferrer'.encode().hex(), 'ugc'.encode().hex()])}
        elif function == 'wp_targeted_link_rel':
            tlr_chunks = ['<a href="https://e.test" target="_blank">x</a>',
                          '<A href="https://e.test" TARGET="_self" rel="nofollow">y</A>',
                          '<a href=\\"https://e.test\\" target=\\"_blank\\">esc</a>',
                          '<a href="https://e.test">no-target</a>',
                          '<a\ntarget="_blank" href="https://e.test">nl</a>',
                          '<a data-target="1" href="x">dt</a>',
                          '<script><a href="https://s.test" target="_blank">in-script</a></script>',
                          '<STYLE><a href="https://c.test" target="_blank">in-style</a></STYLE>',
                          'plain text ', '\n', '<b>bold</b>']
            if rng.random() < 0.08:
                raw = 'a:1:{s:1:"a";s:34:"<a href=\'x\' target=\'_blank\'>hi</a>";}'
            else:
                raw = ''.join(rng.choice(tlr_chunks) for _ in range(rng.randrange(0, 6)))
            item = {'hex': raw.encode().hex(),
                    'filter': rng.choice([None, None, None, False, '', 'noreferrer'.encode().hex()])}
        elif function == 'sanitize_trackback_urls':
            tb_parts = ['http://example.com/tb', 'https://example.com/a?b=1&c=2', 'HTTP://UPPER.TEST/p',
                        'Https://Mixed.Test/x', 'http://', 'https://', 'ftp://bad.test/a', 'javascript:alert(1)',
                        'example.com/no-scheme', 'http://e.test/a"b<c>', 'https://e.test/é', 'http:/broken', '0', '']
            seps = [' ', '  ', '\n', '\r\n', '\r', '\t', '\x0b', '\0']
            raw = (rng.choice(['', ' ', '\t', '\0', '\x0b'])
                   + ''.join(rng.choice(tb_parts) + rng.choice(seps) for _ in range(rng.randrange(0, 6)))
                   + rng.choice(['', ' ', '\n', '\0']))
            item = {'hex': raw.encode().hex(),
                    'filter': rng.choice([None, None, None, '', 'https://filtered.test'.encode().hex()])}
        elif function == 'iso8601_timezone_to_offset':
            tzs = ['Z', 'z', '+0000', '-0000', '+0100', '-0500', '+0530', '-0330', '+1245', '+0915', '-1130',
                   '+0060', '+01300', '+0001', '-0001', '+1400', '-1200', '', '+', '-', 'abc', '+ab00',
                   '+01:30', '+ 530', ' 0100', '+9999', '-0060', '+02120', '+01', '-05', 'UTC']
            if len(out) < len(tzs):
                tz = tzs[len(out)]
            else:
                tz = rng.choice(['+', '-', 'Z', '']) + ''.join(rng.choice('0123456789:ab ') for _ in range(rng.randrange(0, 7)))
            item = {'hex': tz.encode().hex()}
        elif function == 'iso8601_to_datetime':
            dates = ['20240115T12:30:45Z', '20240115T12:30:45+0200', '20240115T12:30:45-0530',
                     '20240715T12:30:45', '2024-01-15T12:30:45Z', '2024-01-15T12:30:45+02:00',
                     '2024-01-15T12:30:45-04:00', '2024-01-15 12:30:45', '2024-01-15T12:30:45.123456Z',
                     '2024-07-15T12:00:00', '2024-01-15T00:00:00+00:00', '2024-01-15T23:59:59-08:00',
                     '2024-02-29T12:00:00Z', '2024-03-10T02:30:00', '2024-11-03T01:30:00',
                     '2024-01-15T12:30Z', '2024-01-15', '20240115T123045Z', '2024-01-15T12:30:45+0530',
                     '2024-02-30T00:00:00Z', 'not-a-date', '2024-13-01T00:00:00', '2024-01-15T25:00:00Z',
                     '2024-01-15T12:30:45+99:00', '  2024-01-15T12:30:45Z  ']
            site_tzs = [('UTC', 0), ('America/New_York', 0), ('Asia/Kolkata', 0), ('Europe/London', 0),
                        ('', 5.5), ('', -4), ('', 0), ('', 9.75)]
            tz_str, gmt_off = rng.choice(site_tzs)
            item = {'date': rng.choice(dates).encode().hex(),
                    'timezone': rng.choice(['user', 'gmt', 'USER', 'GMT', 'invalid', '']).encode().hex(),
                    'tz_string': tz_str, 'gmt_offset': gmt_off}
        elif function == 'format_to_edit':
            chunks = ['<b>hi</b>', '"quote"', "'apos'", '&amp;', '&', '<>', '0', '', 'café', '\n\t', 'x & y < z']
            text = rng.choice(chunks) if len(out) < len(chunks) else ''.join(rng.choices(chunks, k=rng.randrange(0, 6)))
            item = {'hex': text.encode().hex(), 'rich_text': rng.choice([False, True]),
                    'filter': rng.choice([None, None, None, '', '<b>filtered</b>'.encode().hex()])}
        elif function == 'format_for_editor':
            chunks = ['', '0', '<b>hi</b>', '"quote"', "'apos'", '&amp;', '&', '<>', 'café', '\n\t', 'a & b < c > d']
            text = chunks[len(out)] if len(out) < len(chunks) else ''.join(rng.choices(chunks, k=rng.randrange(0, 6)))
            item = {'hex': text.encode().hex(),
                    'default_editor': rng.choice([None, 'html', 'tinymce', 'custom', '']),
                    'filter': rng.choice([None, None, None, '', 'edited'.encode().hex()])}
        elif function == 'wp_pre_kses_less_than_callback':
            chunks = ['<', '<a', '<a href="x">', '< 5', '<5 & 6', '<b>', 'plain', '', '<"quote\'&', 'café < x']
            text = chunks[len(out)] if len(out) < len(chunks) else ''.join(rng.choices(chunks, k=rng.randrange(1, 5)))
            item = {'hex': text.encode().hex()}
        elif function == '_wp_iso_convert':
            if len(out) < 64:
                h = f'{(len(out) * 4) & 0xff:02x}'
            elif len(out) < 128:
                h = f'{((len(out) - 64) * 4 + 3) & 0xff:02X}'
            else:
                h = ''.join(rng.choices('0123456789abcdefABCDEFgZ ', k=rng.randrange(0, 5)))
            item = {'hex': h.encode().hex()}
        elif function == 'wp_iso_descrambler':
            samples = ['plain subject', '=?ISO-8859-1?Q?Hello_World?=', '=?utf-8?q?caf=C3=A9_test?=',
                       '=?ISO-8859-1?Q?a=20b=3Dc=3F?=', 'prefix =?ISO-8859-1?Q?mid_dle?= suffix',
                       '=?ISO-8859-1?B?YmFzZTY0?=', '=?ISO-8859-1?Q?line1\nline2?=',
                       '=?a?Q?=00=ff=FF=zz=1?=', '=?ISO-8859-1?Q?a?= =?ISO-8859-1?Q?b?=', '=?=']
            if len(out) < len(samples):
                s = samples[len(out)]
            else:
                parts = ['=?', 'ISO-8859-1', 'utf-8', '?Q?', '?q?', '?B?', '?=', '_', '=20', '=C3=A9', '=FF',
                         '=0a', '=zz', 'hello', ' ', '\n', '=']
                s = ''.join(rng.choices(parts, k=rng.randrange(1, 8)))
            item = {'hex': s.encode().hex()}
        elif function == '_wp_emoji_list':
            item = {'type': ['entities', 'partials', '', 'other'][len(out)]}
        elif function == 'wp_encode_emoji':
            parts = ['hello ', 'café ', '😀', '❤️', '👨\u200d👩', '🇦🇺', '©', '™', '1️⃣', '👍🏽', '<b>', '</b>', '&#x1f600;', '\n']
            s = ''.join(rng.choices(parts, k=rng.randrange(0, 8)))
            item = {'hex': s.encode().hex()}
        elif function == 'wp_staticize_emoji':
            parts = ['hello ', 'café ', '😀', '❤️', '👨\u200d👩', '🇦🇺', '&#x1f600;', '&#x2764;&#xfe0f;', '&#xfe0f;',
                     '<code>😀</code>', '<pre>😀</pre>', '<script>😀</script>', '<style>😀</style>',
                     '<textarea>😀</textarea>', '<a title="😀">hi</a>', '<p>', '</p>', ' plain ']
            s = ''.join(rng.choices(parts, k=rng.randrange(0, 7)))
            item = {'hex': s.encode().hex(),
                    'emoji_url': rng.choice([None, None, None, 'https://cdn.example/emoji/'.encode().hex()]),
                    'emoji_ext': rng.choice([None, None, None, '.svg'.encode().hex()])}
        elif function == 'wp_staticize_emoji_for_email':
            msgs = [None, '', 'plain text', 'hello 😀 ❤️', '<p>😀</p> <code>😀</code>', 'café 🇦🇺']
            hdrs = [None, '', 'Content-Type: text/html', 'Content-Type: text/html; charset=UTF-8',
                    'content-type: text/html; charset=iso-8859-1', 'Content-Type: text/plain',
                    'From: a@b.com\r\nContent-Type: text/html\r\nX-Test: 1',
                    'From: a@b.com\nContent-Type: text/plain\nContent-Type: text/html',
                    ['From: a@b.com', 'Content-Type: text/html; charset=utf-8'],
                    ['NoColonHeader', '  Content-Type : text/html '],
                    ['Content-Type: TEXT/HTML']]
            msg = rng.choice(msgs)
            hdr = rng.choice(hdrs)
            item = {'has_message': msg is not None,
                    'message': None if msg is None else msg.encode().hex(),
                    'has_headers': hdr is not None,
                    'headers': None if hdr is None else (hdr if isinstance(hdr, list) else hdr.encode().hex()),
                    'headers_is_array': isinstance(hdr, list),
                    'filter': rng.choice([None, None, None, 'text/html'.encode().hex(), 'text/plain'.encode().hex()])}
        elif function in ('get_gmt_from_date', 'get_date_from_gmt'):
            site_tzs = [('', 0.0), ('', 5.5), ('', -4.0), ('UTC', 0.0), ('America/New_York', 0.0),
                        ('Europe/Berlin', 0.0), ('Asia/Tokyo', 0.0), ('Australia/Lord_Howe', 0.0)]
            dates = ['2024-01-15 12:30:45', '2024-07-15 08:00:00', '2024-03-10 02:30:00',
                     '2024-11-03 01:30:00', '2024-02-29 23:59:59', '2024-02-30 10:00:00',
                     '2024-01-01 00:00:00', '1999-12-31 23:59:59', '2024-06-15T14:20:05Z',
                     '2024-06-15T14:20:05+02:00', '2024-06-15', '20240615', 'not-a-date',
                     '2024-13-01 00:00:00', '2024-01-15 25:00:00']
            fmts = ['Y-m-d H:i:s', 'Y-m-d', 'D, d M Y H:i:s O', 'c', 'r', 'U', 'F j, Y g:i a',
                    'Y/m/d \\a\\t H:i', 'l, jS M Y (P)', 'W o L t z N w']
            tz_string, gmt_offset = rng.choice(site_tzs)
            if len(out) < len(dates):
                d = dates[len(out)]
                fmt = fmts[len(out) % len(fmts)]
            else:
                if rng.random() < 0.8:
                    y = rng.choice([1999, 2000, 2020, 2024, 2025, 2026])
                    mo = rng.randint(1, 12)
                    day = rng.randint(1, 28)
                    h = rng.randint(0, 23)
                    mi = rng.randint(0, 59)
                    s = rng.randint(0, 59)
                    sep = rng.choice([' ', ' ', 'T'])
                    tz_suf = rng.choice(['', '', '', 'Z', '+02:00', '-0500'])
                    d = f'{y:04d}-{mo:02d}-{day:02d}{sep}{h:02d}:{mi:02d}:{s:02d}{tz_suf}'
                else:
                    d = rng.choice(dates)
                fmt = rng.choice(fmts)
            item = {'date': d.encode().hex(), 'format': fmt, 'tz_string': tz_string, 'gmt_offset': gmt_offset}
        elif function == 'wp_sprintf':
            pats = ['hello %s', 'hi %s and %s!', '%% literal %s %%', '%2$s before %1$s',
                    '%05d items', '%+d / %-6s / %.3s', '%x %X %o %b %u', '%.2f price',
                    'list: %l.', 'choose %1$l or %2$s', 'trailing %', 'plain text', '']
            arg_pool = ['world', 'café', '42', '-7', '3.14159', '0', '', ['a'], ['a', 'b'], ['a', 'b', 'c', 'd']]
            if len(out) < len(pats):
                pat = pats[len(out)]
                args = [rng.choice(arg_pool) for _ in range(3)]
            else:
                specs = ['%s', '%d', '%04d', '%+d', '%-5s', '%.4s', '%x', '%X', '%.2f', '%l', '%%', '%1$s', '%2$s',
                         ' hello ', ' ', '-', 'x']
                pat = ''.join(rng.choices(specs, k=rng.randrange(0, 6)))
                args = [rng.choice(arg_pool) for _ in range(rng.randrange(0, 4))]
            # Keep %l paired with array or string args, and avoid %d/%f with array args
            item = {'pattern': pat.encode().hex(), 'args': args,
                    'filter': rng.choice([None, None, None, '[CUSTOM]'.encode().hex()])}
        elif function == 'wp_sprintf_l':
            pats = ['%l', '%l.', '%l!', 'no prefix %l', 'plain', '%l and more']
            arg_vals = [[], ['one'], ['one', 'two'], ['one', 'two', 'three'], ['a', 'b', 'c', 'd'],
                        'scalar', '', 0, None, ['é', '日本', '😀']]
            pat = pats[len(out) % len(pats)] if len(out) < len(pats) else rng.choice(pats)
            args = arg_vals[len(out) % len(arg_vals)] if len(out) < len(arg_vals) else rng.choice(arg_vals)
            custom = rng.choice([None, None, None, {'between': ' / ', 'between_last_two': ' / & ', 'between_only_two': ' & '}])
            item = {'pattern': pat.encode().hex(), 'args': args, 'delimiters': custom}
        elif function == 'sanitize_file_name':
            samples = ['simple.jpg', 'My File (1).PNG', 'café résumé.pdf', 'a..b...c.jpg',
                       'foo.php.jpg', 'foo.phtml.jpg', 'foo.jpg.png', 'foo.ab1.txt', 'foo.abcdef.txt',
                       'jpg', 'png', 'mp3', 'unknown', '---._file_name_.___', 'hello\u00a0world\u2003test.txt',
                       'a?b[c]d/e\\f=g<h>i:j;k,l\'m"n&o$p#q*r(s)t|u~v`w!x{y}z%20+1.txt',
                       'quote’«»“”.jpg', 'null\x00byte.txt', 'a\r\n\t  -  b.txt', '']
            if len(out) < len(samples):
                raw = samples[len(out)].encode()
            else:
                parts = ['file', 'My Photo', 'café', '日本語', '.', '..', '...', ' ', '  ', '-', '_', '\t', '\n',
                         '?', '[', ']', '/', '\\', '%20', '+', '’', '«', '»', '\u00a0', '\u3000',
                         '.jpg', '.png', '.php', '.exe', '.txt', '.html', '.ab1', '.xy', 'jpg', 'pdf', b'\xc3\x28']
                raw = b''.join(p if isinstance(p, bytes) else p.encode() for p in rng.choices(parts, k=rng.randrange(1, 7)))
            item = {'hex': raw.hex(),
                    'chars_filter': rng.choice([None, None, None, ['_', 'a']]),
                    'name_filter': rng.choice([None, None, None, 'filtered.bin'.encode().hex()])}
        elif function == 'esc_sql':
            def esc_val(depth=0):
                kind = rng.randrange(0, 6 if depth < 2 else 5)
                if kind == 0:
                    parts = ["O'Reilly", 'a"b', 'c\\d', 'e\nf', 'g\rh', 'i\0j', 'k\x1al', 'plain', 'café', '😀', ' ', '']
                    return {'bytes': ''.join(rng.choices(parts, k=rng.randrange(0, 5))).encode().hex()}
                if kind == 1:
                    return rng.choice([0, 1, -42, 123456])
                if kind == 2:
                    return rng.choice([0.0, 1.5, -3.25])
                if kind == 3:
                    return rng.choice([True, False])
                if kind == 4:
                    return None
                return {'array': [[rng.choice([0, 1, {'bytes': b'k'.hex()}, {'bytes': b"a'b".hex()}]), esc_val(depth + 1)]
                                  for _ in range(rng.randrange(0, 4))]}
            item = {'value': esc_val()}
        elif function in ('wp_init_targeted_link_rel_filters', 'wp_remove_targeted_link_rel_filters', 'wp_kses_version'):
            item = {}
        elif function in ('kses_init_filters', 'kses_remove_filters', 'kses_init'):
            item = {'unfiltered_html': bool(len(out) % 2)}
        elif function == 'wp_pre_kses_block_attributes':
            blocks = [
                '<!-- wp:paragraph {"align":"center","className":"<b>hi</b>"} --><p>Hello</p><!-- /wp:paragraph -->',
                '<!-- wp:template-part {"slug":"header","tagName":"header"} /-->',
                '<!-- wp:template-part {"slug":"header","tagName":"script"} /-->',
                '<!-- wp:group {"metadata":{"name":"<a href=\\"javascript:x\\">link</a><em>ok</em>"}} --><div><!-- wp:heading {"level":2} --><h2>Title</h2><!-- /wp:heading --></div><!-- /wp:group -->',
                'plain text without blocks <b>bold</b>',
                '<!-- wp:custom {"x":["<b>1</b>","<script>2</script>",3,true,null]} /-->',
            ]
            ctxs = ['post', 'data', 'strip', 'user_description', {'b': {}, 'em': {}, 'header': {}}]
            prots = [['http', 'https'], ['https', 'mailto'], []]
            raw = (blocks[len(out) % len(blocks)] if len(out) < len(blocks)
                   else ''.join(rng.choices(blocks, k=rng.randrange(1, 3))))
            item = {'hex': raw.encode().hex(), 'context': rng.choice(ctxs), 'protocols': rng.choice(prots)}
        elif function == 'wp_kses_stripslashes':
            parts = ['\\"', '"', '\\', "\\'", '\\\\"', 'a\\"b', '<a href=\\"http://x\\">', 'plain', '\n', '0', '']
            item = {'hex': ''.join(rng.choices(parts, k=rng.randrange(0, 7))).encode().hex()}
        elif function == 'wp_kses_html_error':
            parts = ['"quoted" rest', '"unclosed rest', "'single' rest", "'unclosed rest", 'token rest',
                     '   leading', 'a="1" b="2"', '"a"\'b\'c d=1', '', '   ']
            s = parts[len(out)] if len(out) < len(parts) else ''.join(rng.choices(parts + ATTR, k=rng.randrange(1, 5)))
            item = {'hex': s.encode().hex()}
        elif function == 'wp_kses_array_lc':
            tags = ['A', 'div', 'SPAN', 'H1', 'Custom-Tag', '0', 'p']
            attrs = ['HREF', 'Class', 'data-X', 'STYLE', 'Title', '0', 'id']
            vals = [True, False, [], {'MaxLen': 10, 'Valueless': 'y'}, '']
            if len(out) == 0:
                val = {'bytes': b'scalar'.hex()}
            else:
                outer = []
                for _ in range(rng.randrange(0, 5)):
                    tk = rng.choice(tags)
                    tk_key = 0 if tk == '0' else {'bytes': tk.encode().hex()}
                    if rng.random() < 0.15:
                        inner_val = True
                    else:
                        inner = []
                        for _ in range(rng.randrange(0, 4)):
                            ak = rng.choice(attrs)
                            ak_key = 0 if ak == '0' else {'bytes': ak.encode().hex()}
                            inner.append([ak_key, rng.choice([True, False, 1])])
                        inner_val = {'array': inner}
                    outer.append([tk_key, inner_val])
                val = {'array': outer}
            item = {'value': val}
        elif function == '_wp_add_global_attributes':
            pool = [
                True, False, None, 'scalar',
                {'array': []},
                {'array': [[{'bytes': b'href'.hex()}, True], [{'bytes': b'target'.hex()}, True]]},
                {'array': [[{'bytes': b'class'.hex()}, False], [{'bytes': b'id'.hex()}, {'array': [[{'bytes': b'required'.hex()}, True]]}]]},
                {'array': [[0, True], [{'bytes': b'src'.hex()}, True]]},
            ]
            if len(out) < len(pool):
                v = pool[len(out)]
            else:
                entries = [[{'bytes': rng.choice(['href', 'src', 'class', 'style', 'data-*', 'role', 'custom', 'title']).encode().hex()},
                            rng.choice([True, False])] for _ in range(rng.randrange(0, 5))]
                v = {'array': entries}
            item = {'value': v}
        elif function == '_wp_kses_decode_entities_chr':
            nums = ['0', '9', '10', '13', '32', '58', '65', '97', '127', '128', '255', '256', '1000', '65535']
            s = nums[len(out)] if len(out) < len(nums) else str(rng.randrange(0, 2000))
            item = {'hex': s.encode().hex()}
        elif function == '_wp_kses_decode_entities_chr_hexdec':
            hexs = ['0', '9', 'a', 'A', '20', '3a', '3A', '41', '61', '7f', '80', 'ff', 'FF', '100', 'ffff']
            s = hexs[len(out)] if len(out) < len(hexs) else f'{rng.randrange(0, 4096):x}'
            item = {'hex': s.encode().hex()}
        elif function in ('wp_kses_named_entities', 'wp_kses_xml_named_entities'):
            names = ['', '0', 'amp', 'lt', 'gt', 'apos', 'quot', 'nbsp', 'copy', 'hellip', 'euro', 'mdash',
                     'Agrave', 'szlig', 'frac12', 'there4', 'unknown', 'AMP', 'bogus12', 'sup1', 'hearts']
            s = names[len(out)] if len(out) < len(names) else rng.choice(names) + rng.choice(['', '', '1', 'x'])
            item = {'hex': s.encode().hex()}
        elif function == 'wp_kses_normalize_entities2':
            nums = ['', '0', '9', '10', '13', '09', '00058', '65', '128', '55295', '55296', '57343', '57344',
                    '65533', '65534', '65535', '65536', '1114111', '1114112', '9999999']
            s = nums[len(out)] if len(out) < len(nums) else ('0' * rng.randrange(0, 4)) + str(rng.randrange(0, 1200000))
            item = {'hex': s.encode().hex()}
        elif function == 'wp_kses_normalize_entities3':
            hexs = ['', '0', '9', 'a', 'A', 'd', '1f', '20', '003a', '003A', '41', 'd7ff', 'd800', 'dfff',
                    'e000', 'fffd', 'fffe', 'ffff', '10000', '10ffff', '110000']
            s = hexs[len(out)] if len(out) < len(hexs) else ('0' * rng.randrange(0, 3)) + f'{rng.randrange(0, 0x120000):x}'
            item = {'hex': s.encode().hex()}
        elif function == '_wp_kses_allow_note_mention_span':
            ctxs = ['pre_comment_content', 'post', 'data', 'strip', '']
            alloweds = [
                {'array': []},
                {'array': [[{'bytes': b'a'.hex()}, {'array': [[{'bytes': b'href'.hex()}, True]]}]]},
                {'array': [[{'bytes': b'span'.hex()}, {'array': [[{'bytes': b'id'.hex()}, True]]}]]},
                {'array': [[{'bytes': b'span'.hex()}, True]]},
                None, False,
            ]
            item = {'allowed': rng.choice(alloweds), 'context': rng.choice(ctxs)}
        elif function == '_wp_kses_sanitize_note_mention_classes':
            samples = [
                '<span class="wp-note-mention user-1">@admin</span>',
                '<span class="wp-note-mention user-42 evil-class">@bob</span>',
                '<span class="evil-only">text</span>',
                '<span class="user-0 user-01 user-99 wp-note-mention">@x</span>',
                '<span class=\\"wp-note-mention user-7 bad\\">@slashed</span>',
                '<p class="keep-me"><span class="drop-me">hi</span></p>',
                'plain text', '',
            ]
            s = samples[len(out) % len(samples)] if len(out) < len(samples) * 2 else ''.join(rng.choices(samples, k=2))
            item = {'hex': s.encode().hex(), 'active': rng.random() < 0.75, 'non_string': rng.random() < 0.05}
        elif function in ('_wp_kses_restricts_attribute_values', '_wp_kses_directive_binds_value_restricted_attribute'):
            policies = [
                False, True, {'array': []},
                {'array': [[{'bytes': b'href'.hex()}, True], [{'bytes': b'data-*'.hex()}, True]]},
                {'array': [[{'bytes': b'download'.hex()}, {'array': [[{'bytes': b'valueless'.hex()}, {'bytes': b'y'.hex()}]]}]]},
                {'array': [[{'bytes': b'type'.hex()}, {'array': [[{'bytes': b'required'.hex()}, True], [{'bytes': b'values'.hex()}, {'array': [[0, {'bytes': b'application/pdf'.hex()}]]}]]}],
                           [{'bytes': b'id'.hex()}, True], [{'bytes': b'data-*'.hex()}, True], [{'bytes': b'disabled'.hex()}, False]]},
                {'array': [[{'bytes': b'width'.hex()}, {'array': [[{'bytes': b'maxval'.hex()}, 100]]}],
                           [{'bytes': b'title'.hex()}, True], [{'bytes': b'data-*'.hex()}, {'array': [[{'bytes': b'maxlen'.hex()}, 10]]}]]},
            ]
            directives = [
                'data-wp-bind--id', 'data-wp-bind--type', 'data-wp-bind--href', 'data-wp-bind--disabled',
                'data-wp-bind--unknown', 'data-wp-bind--data-foo', 'data-wp-bind--data-BAD',
                'data-wp-bind--id---unique', 'data-wp-bind--type---unique', 'data-wp-text', 'class', '',
            ]
            item = {'attrs': rng.choice(policies), 'directive': rng.choice(directives).encode().hex()}
        elif function == '_wp_kses_allow_pdf_objects':
            urls = [
                'http://127.0.0.1:8081/wp-content/uploads/2026/01/doc.pdf',
                'https://127.0.0.1:8081/wp-content/uploads/doc.pdf',
                'http://127.0.0.1:8081/wp-content/uploads/doc.pdf?x=1',
                'http://127.0.0.1:8081/wp-content/uploads/doc.pdf#page=2',
                'http://127.0.0.1:8081/wp-content/uploads/doc.txt',
                'http://evil.example.com/doc.pdf',
                'https://uploads.example.test:8443/files/report.pdf',
                '/wp-content/uploads/doc.pdf', '',
            ]
            uploads = [
                'http://127.0.0.1:8081/wp-content/uploads',
                'https://uploads.example.test:8443/files',
                'http://example.com/wp-content/uploads',
            ]
            item = {'url': rng.choice(urls).encode().hex(), 'upload_url': rng.choice(uploads).encode().hex()}
        elif function == 'wp_kses_check_attr_val':
            checks = [
                ('maxlen', 5), ('maxlen', 0), ('minlen', 3), ('minlen', 0),
                ('maxval', 100), ('maxval', 0), ('minval', 10), ('minval', 1),
                ('valueless', 'y'), ('valueless', 'Y'), ('valueless', 'n'), ('valueless', 'N'),
                ('values', ['left', 'right', 'center']), ('values', ['application/pdf']),
                ('value_callback', '_wp_kses_allow_pdf_objects'),
                ('unknown_check', 1), ('MAXLEN', 4),
            ]
            vals = ['', 'a', 'abc', 'abcdef', '0', '10', '100', '999999', '1000000', '  42  ', '42\n',
                    '       1', '-5', 'left', 'LEFT', 'top',
                    'http://127.0.0.1:8081/wp-content/uploads/a.pdf', 'http://evil.com/a.pdf']
            chk, cval = checks[len(out) % len(checks)] if len(out) < len(checks) else rng.choice(checks)
            val = rng.choice(vals)
            vless = rng.choice(['y', 'n'])
            item = {'value': val.encode().hex(), 'vless': vless.encode().hex(),
                    'checkname': chk.encode().hex(), 'checkvalue': cval}
        elif function == 'safecss_filter_attr':
            css_samples = [
                'color: red', 'color: red; font-size: 12px;', 'width: 100px; height: calc(100% - 20px)',
                'background-image: url(http://example.com/a.png)',
                'background-image: url("https://example.com/a.png"), linear-gradient(red, blue)',
                'background-image: url(javascript:alert(1))',
                'background: repeating-radial-gradient(circle, var(--a), rgb(1, 2, 3))',
                '--custom-var: 10px; color: var(--custom-var, red)',
                '--bg-url: url(https://example.com/bg.jpg)',
                '--bad-url: url(javascript:bad)',
                'transform: rotate(45deg) scale(1.5) translate3d(1px, 2px, 3px)',
                'clip-path: polygon(0 0, 100% 0, 100% 100%)',
                'unknown-prop: 10px; color: blue',
                'color: expression(alert(1))', 'color: red /* comment */', 'color: a\\b',
                'border: 1px solid #000;\n\tpadding: 4px;\rmargin: 0;',
                'just-a-token-no-colon', '', '   ;  ; ',
            ]
            s = (css_samples[len(out)] if len(out) < len(css_samples)
                 else '; '.join(rng.choices(css_samples, k=rng.randrange(1, 4))))
            allow_filter = rng.choice([None, None, None, True, False])
            style_filter = rng.choice([None, None, None, [], ['color', 'width', '--*']])
            item = {'hex': s.encode().hex(), 'allow_filter': allow_filter, 'style_filter': style_filter}
        elif function == 'wp_kses_allowed_html':
            ctxs = [
                '', 'post', 'data', 'strip', 'entities', 'user_description',
                'pre_term_description', 'pre_user_description', 'custom_ctx',
                {'a': {'href': True}, 'b': {}},
            ]
            filter_modes = [None, None, 'add_input', 'add_custom']
            item = {'context': ctxs[len(out) % len(ctxs)], 'filter_mode': rng.choice(filter_modes)}
        elif function == 'wp_kses_hook':
            ctxs = ['post', 'data', 'strip', {'a': {'href': True}}]
            prots = [['http', 'https'], ['mailto']]
            s = pieces(rng, ATTR + TAGS, 6)
            item = {'hex': s.hex(), 'context': rng.choice(ctxs),
                    'protocols': rng.choice(prots),
                    'filter': rng.choice([None, None, 'filtered'.encode().hex()])}
        elif function == 'wp_kses_attr_check':
            names = ['href', 'HREF', 'title', 'class', 'style', 'data-foo', 'data-BAD!', 'data-',
                     'download', 'type', 'onclick', 'data-wp-bind--type', 'data-wp-bind--id']
            vals = ['http://example.com/', 'color: red', 'color: expression(1)', 'application/pdf',
                    'text/html', 'my-class', '', 'val']
            el = rng.choice(['a', 'span', 'div', 'object', 'unknown'])
            nm = rng.choice(names)
            vl = rng.choice(vals)
            vless = rng.choice(['n', 'n', 'y'])
            whole = nm if vless == 'y' else f'{nm}="{vl}"'
            item = {'name': nm.encode().hex(), 'value': vl.encode().hex(), 'whole': whole.encode().hex(),
                    'vless': vless.encode().hex(), 'element': el.encode().hex()}
        elif function == 'wp_kses_attr':
            els = ['a', 'A', 'img', 'div', 'span', 'p', 'object', 'script', 'br', 'hr']
            attrs_pool = [
                '', ' href="http://example.com" title="hi"', ' href="javascript:alert(1)"',
                ' style="color: red; bad: 1" class="c"', ' style="bad: 1"',
                ' data-x="1" data-y="2" onclick="evil()"', ' download', ' download="file"',
                ' data="http://127.0.0.1:8081/wp-content/uploads/a.pdf" type="application/pdf"',
                ' data="http://evil.com/a.pdf" type="application/pdf"',
                ' type="application/pdf" /', ' class="x" /',
            ]
            item = {'element': rng.choice(els).encode().hex(),
                    'attr': rng.choice(attrs_pool).encode().hex(),
                    'context': rng.choice(['post', 'data', 'strip'])}
        elif function in ('wp_kses_split2', '_wp_kses_split_callback'):
            tokens = [
                '>', '<a href="http://example.com" onclick="x">link', '<a href=\\"http://example.com\\">',
                '</a>', '</ a >', '<div class="c" style="color:red">', '<script>', '</script>',
                '<!-- a comment -->', '<!-- a -- b --->', '<!-- <script>alert(1)</script> -->',
                '<!-->', '</1bad>', '</1bad <b title="x">>', '<!invalid <a href="http://e.com">>',
                '<!DOCTYPE html>', '<:::>', '<img src="http://example.com/a.png" />',
                '<object data="http://evil/a.pdf" type="application/pdf" />',
                '<object data="http://evil/a.pdf" type="application/pdf">',
            ]
            tok = tokens[len(out) % len(tokens)] if len(out) < len(tokens) else rng.choice(tokens)
            item = {'hex': tok.encode().hex(), 'context': rng.choice(['post', 'data', 'strip'])}
        elif function in ('wp_kses_split', 'wp_kses', 'wp_kses_post', 'wp_filter_kses', 'wp_filter_post_kses', 'wp_filter_nohtml_kses'):
            snippets = [
                '<p class="lead">Hello <b>world</b> &amp; friends!</p>',
                '<a href="javascript:alert(1)" title="click">bad</a> <a href="https://example.com">good</a>',
                '<div style="color: red; width: calc(100% - 10px); evil: expression(1)">styled</div>',
                'Stray > and < and <!-- comment -- with --- dashes -->',
                '</1bogus <b>tag</b>> and <!lower <a href="http://x.com">link</a>>',
                'Slashed \\"quotes\\" and \\\'single\\\' and \\\\backslash',
                'Entities &copy; &#00058; &#x003a; &unknown; \x00control\x07',
                '<span class="wp-note-mention user-5 extra">@user</span>',
                '<!-- wp:paragraph {"className":"<b>x</b>"} --><p>Block</p><!-- /wp:paragraph -->',
                '',
            ]
            s = (snippets[len(out) % len(snippets)] if len(out) < len(snippets)
                 else ' '.join(rng.choices(snippets, k=rng.randrange(1, 4))))
            ctx = rng.choice(['post', 'data', 'strip', 'pre_comment_content', 'user_description'])
            item = {'hex': s.encode().hex(), 'context': ctx}
        elif function == 'wp_kses_post_deep':
            leaves = [
                '<b>bold</b> <script>bad()</script>',
                '<a href="javascript:x">link</a>',
                'plain &amp; text',
                123, True, False, None,
            ]
            if len(out) < len(leaves):
                v = {'bytes': leaves[len(out)].encode().hex()} if isinstance(leaves[len(out)], str) else leaves[len(out)]
            else:
                arr = []
                for i in range(rng.randrange(0, 4)):
                    lv = rng.choice(leaves)
                    val = {'bytes': lv.encode().hex()} if isinstance(lv, str) else lv
                    arr.append([{'bytes': f'k{i}'.encode().hex()}, val])
                v = {'array': arr}
            item = {'value': v}
        elif function == 'wp_kses_uri_attributes':
            item = {} if (uris := URIS[len(out)]) is None else {'uris': uris}
        elif function == 'antispambot':
            emails = [
                b'noreply@example.com',
                b'user.name+tag@sub.example.co.uk',
                'café@bücher.de'.encode('utf-8'),
                b'b\xfccher@library.de',
                '😀@emoji.test'.encode('utf-8'),
                b'invalid\xc0\xaf@domain\xe2\x8c.org',
                b'',
                b'@',
                b'a@b@c',
                '日本@example.jp'.encode('utf-8'),
            ]
            if len(out) < len(emails):
                raw = emails[len(out)]
            else:
                chunks = [b'a', b'z', b'0', b'@', b'.', b'-', b'+', b'_', 'é'.encode(), 'ü'.encode(),
                          '😀'.encode(), b'\xfc', b'\xc0', b'\xe2\x8c', b'user', b'example.com']
                raw = b''.join(rng.choices(chunks, k=rng.randrange(0, 8)))
            item = {
                'hex': raw.hex(),
                'hex_encoding': rng.choice([0, 0, 1, 1, -1]),
                'seed': rng.randrange(1, 2**31),
            }
        else:
            words = {'tag_escape': TAGS, 'sanitize_mime_type': MIME, 'sanitize_locale_name': LOCALE}[function]
            item = {'hex': pieces(rng, words, 6).hex(),
                    'filter': rng.choice([None, None, None, '', 'filtered'.encode().hex()])}
        out.append(item)
    return out
