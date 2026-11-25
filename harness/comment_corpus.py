"""Inputs for wp-includes/comment.php and comment-template.php helpers; results come from pinned PHP."""
import random

COMMENT = 'wp-includes/comment.php'
TEMPLATE = 'wp-includes/comment-template.php'
COUNTS = {
    'get_comment_statuses': 4,
    'get_default_comment_status': 96,
    'separate_comments': 64,
    'wp_get_comment_fields_max_lengths': 16,
    'wp_check_comment_data_max_lengths': 96,
    'wp_check_comment_disallowed_list': 160,
    'privacy_ping_filter': 32,
    'wp_should_disable_pings_for_environment': 12,
    'wp_maybe_disable_xmlrpc_pingback_for_environment': 24,
    'wp_cache_set_comments_last_changed': 8,
    'wp_lazyload_comment_meta': 16,
    'wp_throttle_comment_flood': 96,
    'wp_transition_comment_status': 128,
    '_clear_modified_cache_on_transition_comment_status': 48,
    '_close_comments_for_old_post': 128,
    '_close_comments_for_old_posts': 96,
    'get_comment_pages_count': 160,
    'wp_maybe_disable_outgoing_pings_for_environment': 12,
    'wp_defer_comment_counting': 64,
    'wp_update_comment_count': 96,
}
SOURCES = {}
FUNCTIONS = {name: (SOURCES.get(name, COMMENT), count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode()).hex()}


def arr(pairs):
    """A PHP array in the transport form: [[key, value], ...]; str keys and values become hex."""
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def filter_spec(rng, rets):
    """No filter, a pass-through filter, or one returning a fixed value."""
    pick = rng.random()
    if pick < .4:
        return None
    if pick < .55:
        return {'pass': True}
    return {'ret': rng.choice(rets)}


POST_TYPES = ['post', 'page', 'attachment', 'wp_block', 'nav_menu_item', 'revision', 'wp_template',
              'custom_unknown', '', 'Post', 'PAGE', 'wp_navigation', 'customize_changeset']
COMMENT_TYPES = ['comment', 'pingback', 'trackback', '', 'note', 'Pingback', 'review', 'comment ', 'pings']
STATUS_OPTIONS = [hx('open'), hx('closed'), hx(''), hx('0'), 0, 1, None, hx('weird'), True]
TYPE_POOL = ['comment', 'trackback', 'pingback', '', None, 'pings', 'review', 'note', '0', '5', 'Comment',
             '00', 'comment ', 'é', '5', 'trackback']
KEYS = ['viagra', 'Cheap Pills', 'a.b', 'x#y', '(x)', 'ünï', 'ÄÖ', '0', ' ', '', 'spam\n\nfoo', '  trim  ',
        '1.2.3', 'CASEfold', 'İ', 'K', 'ß', '[abc]', 'a|b', 'x*', '\\d', 'bad\n0\nviagra', '^start', 'end$',
        b'\xff\xfe', '😀', '10.0.0.', 'curl/', 'http://spam', 'a\r\nb', '\tviagra\t', '%']
SUBJECTS = ['', 'Alice', 'alice@example.com', 'http://example.com/spam', 'Buy VIAGRA now', 'cheap pills',
            '<b>vi</b>agra', 'v<i>i</i>agra', 'a.b', 'axb', 'x#y', 'X#Y', '(x)', 'x', 'ÜNÏ', 'ünï', 'äö', 'ÄÖ',
            '0', 'casefold', 'CaseFold', 'ß', 'ẞ', 'SS', 'i̇', 'i', 'İ', 'k', 'K', '[abc]', 'b', '1.2.3',
            '1x2x3', '10.0.0.5', '192.168.1.1', 'Mozilla/5.0 (curl/8.0)', 'spam\nfoo', 'start here', 'the end',
            b'\xff', b'bad\xc3(', '😀 smile', '<p>cheap</p> <em>pills</em>', '<script>viagra</script>', 'a|b', 'a',
            '50% off', '\\d', '5']
SITES = [hx(''), hx('http://a.example/ping'), hx('http://a.example\nhttp://b.example'), arr([(0, 'http://x')]), 0, None, True]
BLOG_PUBLIC = [hx('0'), hx('1'), hx(''), hx('2'), hx('00'), hx(' 0'), 0, 1, None, True, hx('-1')]


def string_of(rng, length):
    """A string of exactly `length` bytes mixing ASCII and two-byte characters."""
    wide = rng.randint(0, length // 2) if rng.random() < .5 else 0
    return ('é' * wide + 'a' * (length - 2 * wide)).encode()


def val(x):
    return hx(x) if isinstance(x, (str, bytes)) else x


STATUS_POOL = ['hold', 'approve', 'approved', 'unapproved', 'spam', 'trash', 'post-trashed', 0, 1, '0', '1', '', 'x y',
               2, True, False, None, 'Approved', 'HOLD', ' 1']
OLD_DATES = ['2000-01-01 00:00:00', '1970-01-01 00:00:00', '2010-06-15 12:30:00', '2999-12-31 23:59:59',
             '0000-00-00 00:00:00', 'garbage', '', '2038-01-19 03:14:08', '1999-12-31 23:59:59']
CLOSE_POST_TYPES = ['post', 'page', 'attachment', 'custom', '', 'Post']
CLOSE_OPTIONS = ['1', '0', '', 1, 0, None, 'yes']
CLOSE_DAYS = ['0', '', '1', '30', 1, 365, 100000, 5000000, None, 'abc', '-5', -1]
TYPE_FILTERS = [None, {'pass': True}, {'ret': arr([(0, 'post'), (1, 'page')])}, {'ret': arr([])},
                {'ret': arr([(0, 'attachment')])}, {'ret': arr([(0, 'custom'), (1, 'post')])}]


def programs(function):
    rng = random.Random(20261125 + list(COUNTS).index(function))
    out = []
    for n in range(COUNTS[function]):
        if function == 'get_comment_statuses':
            item = {}
        elif function == 'get_default_comment_status':
            item = {
                'post_type': hx(rng.choice(POST_TYPES)), 'comment_type': hx(rng.choice(COMMENT_TYPES)),
                'comment_status': rng.choice(STATUS_OPTIONS), 'ping_status': rng.choice(STATUS_OPTIONS),
                'filter': filter_spec(rng, [hx('open'), hx('closed'), None, 5, hx('')]),
            }
        elif function == 'separate_comments':
            types = [rng.choice(TYPE_POOL) for _ in range(rng.choice([0, 1, 2, 3, 5, 8, 12]))]
            item = {'types': [None if t is None else hx(t) for t in types]}
        elif function == 'wp_get_comment_fields_max_lengths':
            item = {'filter': filter_spec(rng, [
                arr([('comment_author', 10), ('comment_author_email', 20), ('comment_author_url', 30), ('comment_content', 40)]),
                arr([]), 5, None, hx('x'), True,
                arr([('comment_author', 245), ('comment_content', 65525), ('extra', 1)]),
            ])}
        elif function == 'wp_check_comment_data_max_lengths':
            small = rng.random() < .6
            limits = {'comment_author': 245, 'comment_author_email': 100, 'comment_author_url': 200,
                      'comment_content': 65525}
            filt = None
            if small:
                limits = {k: rng.choice([0, 1, 5, 10, 33]) for k in limits}
                shown = {k: (str(v) if rng.random() < .2 else v) for k, v in limits.items()}
                filt = {'ret': arr(list(shown.items()))}
                limits = {k: int(v) for k, v in shown.items()}
            data = []
            for field in limits:
                if rng.random() < .65:
                    limit = limits[field]
                    length = max(0, limit + rng.choice([-2, -1, 0, 0, 1, 1, 2])) if (small or limit < 1000) else 40
                    pick = rng.random()
                    if pick < .12:
                        value = None
                    elif pick < .2:
                        value = rng.choice([0, 123, True, False])
                    else:
                        value = hx(string_of(rng, length))
                    data.append((field, value))
            if n == 0 and not small:
                filt = None
                data = [('comment_content', hx(string_of(rng, 65525)))]
            if n == 1 and not small:
                filt = None
                data = [('comment_content', hx(string_of(rng, 65526)))]
            item = {'data': arr(data), 'filter': filt}
        elif function == 'wp_check_comment_disallowed_list':
            picks = [rng.choice(KEYS) for _ in range(rng.choice([0, 1, 1, 2, 3, 5]))]
            raw = b'\n'.join(k if isinstance(k, bytes) else k.encode() for k in picks)
            if rng.random() < .1:
                raw = b'\xff' + raw
            item = {
                'keys': hx(raw),
                'fields': [hx(rng.choice(SUBJECTS) if rng.random() < .85 else '') for _ in range(6)],
                'listen': rng.random() < .3, 'listen_deprecated': rng.random() < .3,
            }
            if rng.random() < .4:
                word = rng.choice([s for s in KEYS if isinstance(s, str) and s.strip() and s.strip() != '0'])
                item['keys'] = hx(word)
                item['fields'][rng.randrange(6)] = hx(rng.choice([word, word.upper(), word.lower(), '<b>' + word + '</b>',
                                                                  'pre ' + word + ' post']))
        elif function == 'privacy_ping_filter':
            item = {'blog_public': rng.choice(BLOG_PUBLIC), 'sites': rng.choice(SITES)}
        elif function == 'wp_should_disable_pings_for_environment':
            item = {'filter': filter_spec(rng, [True, False, None, hx('yes'), 0, 1])}
        elif function == 'wp_maybe_disable_xmlrpc_pingback_for_environment':
            methods = [('pingback.ping', hx('x')), ('pingback.extensions.getPingbacks', hx('y')),
                       ('wp.getPosts', hx('z')), ('demo.sayHello', 0)]
            rng.shuffle(methods)
            item = {'methods': arr(methods[:rng.choice([0, 1, 2, 3, 4])]),
                    'filter': filter_spec(rng, [True, False, None, 1, 0, hx('')])}
        elif function == 'wp_cache_set_comments_last_changed':
            prev = rng.choice([None, '0.10000000 1600000000', '0.50000000 1700000000'])
            item = {'prev': prev.encode().hex() if prev is not None else None}
        elif function == 'wp_lazyload_comment_meta':
            item = {'comment_ids': rng.choice([[], [1], [1, 2, 3], [5, 2, 5, 8]])}
        elif function == 'wp_throttle_comment_flood':
            last = 1_700_000_000 + rng.randint(0, 5)
            delta = rng.choice([-5, 0, 1, 14, 15, 16, 100, 14.9, 15.0, 15.1, 14.999, 3600])
            new = last + delta
            conv = lambda x: rng.choice([x, hx(str(x)), x]) if isinstance(x, int) else x
            item = {'block': rng.choice([False, True, 0, 1, hx('x'), hx(''), hx('0'), None, 2.5, hx('false'), 0.0]),
                    'last': conv(last), 'new': conv(new)}
        elif function == 'wp_transition_comment_status':
            item = {'new': val(rng.choice(STATUS_POOL)), 'old': val(rng.choice(STATUS_POOL)),
                    'comment_type': hx(rng.choice(['comment', 'pingback', 'trackback', '', 'note', 'a b', 'review'])),
                    'comment_id': rng.choice([1, 5, 99, 0, hx('7'), hx('')])}
        elif function == '_clear_modified_cache_on_transition_comment_status':
            primed = [tz for tz in ('server', 'gmt', 'blog', 'other') if rng.random() < .7]
            item = {'primed': primed, 'new': val(rng.choice(STATUS_POOL + ['approved'] * 6)),
                    'old': val(rng.choice(STATUS_POOL + ['approved'] * 3))}
        elif function == '_close_comments_for_old_post':
            item = {'open': rng.choice([True, False, True, True, hx('open'), 1, 0, None]),
                    'close_old': val(rng.choice(CLOSE_OPTIONS)), 'days': val(rng.choice(CLOSE_DAYS)),
                    'post_type': hx(rng.choice(CLOSE_POST_TYPES)), 'post_date_gmt': hx(rng.choice(OLD_DATES)),
                    'filter': filter_spec(rng, [arr([(0, 'post'), (1, 'page')]), arr([]), arr([(0, 'attachment')]),
                                                arr([(0, 'custom'), (1, 'post')])])}
        elif function == '_close_comments_for_old_posts':
            posts = [{'post_type': hx(rng.choice(CLOSE_POST_TYPES)), 'post_date_gmt': hx(rng.choice(OLD_DATES)),
                      'comment_status': hx(rng.choice(['open', 'closed'])), 'ping_status': hx(rng.choice(['open', 'closed']))}
                     for _ in range(rng.choice([0, 1, 1, 1, 2, 3]))]
            item = {'posts': posts, 'singular': rng.random() < .75, 'close_old': val(rng.choice(CLOSE_OPTIONS)),
                    'days': val(rng.choice(CLOSE_DAYS)),
                    'filter': filter_spec(rng, [arr([(0, 'post'), (1, 'page')]), arr([]), arr([(0, 'attachment')])])}
        elif function == 'get_comment_pages_count':
            parents = [0, 0, 0, 0, 1, 2, 0, hx('0'), hx(''), hx('3'), None, 5, 0, 7]
            comments = [rng.choice(parents) for _ in range(rng.choice([0, 1, 2, 5, 8, 11, 20]))]
            query_comments = [rng.choice(parents) for _ in range(rng.choice([0, 0, 3, 7]))]
            item = {'comments': rng.choice([None, comments, comments, []]) if rng.random() < .8 else None,
                    'per_page': rng.choice([None, None, 0, 1, 2, 3, 5, 10, -1, -3]),
                    'threaded': rng.choice([None, None, True, False, 0, 1]),
                    'max_pages': rng.choice([0, 0, 0, 0, 0, 3, 7, hx('4')]),
                    'query_comments': query_comments,
                    'query_per_page': rng.choice([None, None, 0, 2, 4, 20, hx('3'), hx('')]),
                    'page_comments': rng.choice([hx('1')] * 6 + [hx('0'), hx(''), 1, 0, None]),
                    'option_per_page': rng.choice([hx('2'), hx('3'), hx('4'), hx('10'), hx('0'), hx(''), 5, 0, hx('3')]),
                    'thread_comments': rng.choice([hx('1'), hx('0'), hx(''), 1, 0])}
            item['comments'] = None if item['comments'] is None else [val(c) for c in item['comments']]
            item['query_comments'] = [val(c) for c in item['query_comments']]
        elif function == 'wp_maybe_disable_outgoing_pings_for_environment':
            item = {'filter': filter_spec(rng, [True, False, None, 1, 0, hx('')])}
        elif function in ('wp_defer_comment_counting', 'wp_update_comment_count'):
            steps = []
            for _ in range(rng.choice([1, 2, 3, 5, 7])):
                if rng.random() < .4:
                    steps.append(['defer', rng.choice([True, False, None, None])])
                else:
                    steps.append(['update', rng.choice([None, 0, 990001, 990001, 990002, 990003, 5000000]),
                                  rng.random() < .3])
            item = {'steps': steps}
        else:
            raise ValueError(function)
        out.append(item)
    return out
