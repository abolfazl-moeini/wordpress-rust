"""Supported sanitize_option branches; remaining branches stay explicit gaps."""
import random

ABSINT_OPTIONS = ['thumbnail_size_w', 'thumbnail_size_h', 'medium_size_w', 'medium_size_h',
                 'medium_large_size_w', 'medium_large_size_h', 'large_size_w', 'large_size_h',
                 'mailserver_port', 'comment_max_links', 'page_on_front', 'page_for_posts',
                 'rss_excerpt_length', 'default_category', 'default_email_category',
                 'default_link_category', 'close_comments_days_old', 'comments_per_page',
                 'thread_comments_depth', 'users_can_register', 'start_of_week', 'site_icon',
                 'fileupload_maxk']


def programs():
    names = ABSINT_OPTIONS + ['posts_per_page', 'posts_per_rss', 'default_ping_status',
                             'default_comment_status', 'blog_charset', 'blog_public', 'gmt_offset',
                             'custom_option', 'custom_é']
    values = [None, False, True, 0, 1, -1, -2, 1.5, -0.5, '', '0', '-0', ' 42suffix',
              '1e3', '1e-3', '1e', '1.2.3', '-9223372036854775808', 9223372036854775807,
              'utf-8 é /\\<>', [], [1], {'nested': [False]}, '  -.5\t', 'NAN', '+42', '\0']
    cases = [{'name': name, 'value': value} for name in names for value in values]
    rng = random.Random(20261118)
    while len(cases) < 2048:
        name = rng.choice(names)
        value = rng.choice(values) if rng.randrange(2) else ''.join(rng.choice('0123456789eE+-. :\txyzé') for _ in range(rng.randrange(1, 30)))
        case = {'name': name, 'value': value}
        if rng.randrange(5) == 0:
            case['filter'] = rng.choice(values)
        cases.append(case)
    return cases
