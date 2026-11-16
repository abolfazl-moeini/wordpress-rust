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
    for name in ['admin_email', 'new_admin_email']:
        for address in ['you@example.com', 'USER@Example.COM', ' user +name@ -example-.com ',
                        'user name@ex!ample.c?om', 'user@ex..ample.com', 'user@.example.com.',
                        'üser@example.com', 'user@例え.example.com']:
            for filtered in [False, True]:
                case = {'name': name, 'value': address}
                if filtered:
                    case['filter'] = {'email': address}
                cases.append(case)
    assert len(cases) == 2080
    for name in ['blogname', 'blogdescription']:
        for value in [None, False, True, 0, 1, -1, 1.5, '', '0', 'My Site',
                      '<b>A&B</b>', "O'Reilly \"quoted\"", '&amp; &bogus; &apos;',
                      '&#039; &#x2E; &amp;#x2E;', '😀 café', 'nul\0name']:
            for mode in range(4):
                case = {'name': name, 'value': value, 'observe_escape': True}
                if mode == 1:
                    case['escape_filter'] = {'escaped': True}
                elif mode == 2:
                    case['filter'] = False
                elif mode == 3:
                    case['escape_filter'] = 'filtered<&'
                    case['filter'] = {'setting': name}
                cases.append(case)
    assert len(cases) == 2208
    for name in ['home', 'siteurl', 'ping_sites']:
        values = (['https://example.com', 'HTTP://Example.com/a b', ' https://a/?x=1&y=2',
                   'http://[::1]/a[b]', 'https://é.example/😀', 'http://a/%0d',
                   'prefix http://a', 'javascript:http://a', 'http://a/"<>',
                   'http://a/?x=\'&copy;', 'http://a:65536/[b]', 'http://a/0']
                  if name != 'ping_sites' else
                  ['', '0', ' \n\t', 'example.com', 'https://a\nhttp://b',
                   '0\nhttps://a\n\n', 'javascript:bad\nhttps://good',
                   ' https://a \r\n http://b ', 'mailto:a%0d\nhttps://b',
                   'http://[::1]/[a]', 'feed:feed:http://a', 'https://é.example/😀'])
        for value in values:
            for mode in range(4):
                case = {'name': name, 'value': value, 'observe_url': True}
                if mode == 1:
                    case['escape_filter'] = 'https://filtered.example/?a=1&b=2'
                elif mode == 2:
                    case['escape_filter'] = False
                elif mode == 3:
                    case['filter'] = {'setting': name}
                cases.append(case)
    assert len(cases) == 2352
    for name in ['permalink_structure', 'category_base', 'tag_base', 'moderation_keys', 'disallowed_keys']:
        if name == 'permalink_structure':
            values = ['', '/%postname%/', '/%year%/%monthnum%/%day%/%postname%/',
                      'index.php/%post_id%', '%anything%', 'prefix%two words%',
                      '/%é%/', '/%a\nb%/', 'http://a/%postname%/',
                      'https://a/%postname%/', 'http://a/http:///%tag%/', 'javascript:invalid']
        elif name in ['category_base', 'tag_base']:
            values = ['', 'category', '/topics/', 'topic name', 'HTTP://a/base',
                      'https://a/base', 'javascript:invalid', 'http://a/http://b',
                      'http://[::1]/a[b]', 'café/😀', 'index.php/base', '?x=a&y=b']
        else:
            values = ['', '0', 'one', ' one \n two\r\n one ', '0\n00\n0.0\nfalse',
                      'One\none\nOne', '\0one\0\n\vone\v', '\fone\f\none',
                      'é\n😀\né', 'a\r b\na\t b', 'a\n\n b\n b ', '1\n01\n1']
        for value in values:
            for mode in range(4):
                case = {'name': name, 'value': value}
                if name in ['permalink_structure', 'category_base', 'tag_base']:
                    case['observe_url'] = True
                    if mode == 1:
                        case['escape_filter'] = 'http://filtered/%custom%/http://'
                    elif mode == 2:
                        case['escape_filter'] = False
                if mode == 3:
                    case['filter'] = {'setting': name}
                cases.append(case)
    assert len(cases) == 2592
    for name in ['date_format', 'time_format', 'mailserver_url', 'mailserver_login',
                 'mailserver_pass', 'upload_path']:
        for value in ['', '0', 'Y-m-d', 'g:i a', '<b>safe</b> & raw',
                      'a < b & c <', '<<b>x</b>>', '<script>x</script>tail',
                      '<!-- wp:paragraph {"text":"<b>x</b>"} /-->',
                      'café 😀', '&amp; &#x41; &bogus;', 'nul\0value',
                      '<a title="a>b">x</a>', '<?php echo "x";?>tail',
                      ' a\r\nb\t ', 'user"pass\\path']:
            for mode in range(4):
                case = {'name': name, 'value': value, 'defaults': True, 'observe_escape': True}
                if mode == 1:
                    case['escape_filter'] = 'filtered<&'
                elif mode == 2:
                    case['filter'] = False
                elif mode == 3:
                    case['filter'] = {'setting': name}
                cases.append(case)
    assert len(cases) == 2976
    return cases


def email_programs():
    """Target each source context, then deterministic byte/Unicode mutations."""
    values = ['', 'a@b.c', '@a.com', '@@a.com', 'no-at-here', 'a@..', 'a@.',
              'a@ . ', 'a@localhost', 'a@!.?', 'a@-abc.com', 'a@abc-.com',
              'a@abc..com', 'a@example.com', 'UPPER@Example.COM', 'a+b@sub.example.com',
              'a\n@example.com', 'a\r\n@example.com', 'a@exam\nple.com',
              'a@exam\fple.com', 'é@example.com', 'user@例え.テスト',
              'a!#$%&\'*+/=?^_`{|}~.-@example.com', '"user"@example.com',
              'a@.-a!.b?-.', 'a@\0example.com', 'a\0b@example.com']
    cases = [{'email': value} for value in values]
    for value in values:
        for replacement in [False, None, 0, '', 'filtered', [], {'filtered': True}]:
            cases.append({'email': value, 'filter': replacement})
    rng = random.Random(20261116)
    alphabet = 'abcXYZ012.!#$%&\'*+/=?^_`{|}~-@ \t\n\r\0\v\fé☃'
    while len(cases) < 2048:
        local = ''.join(rng.choices(alphabet, k=rng.randrange(0, 24)))
        domain = ''.join(rng.choices(alphabet, k=rng.randrange(0, 24)))
        cases.append({'email': rng.choice([local + '@' + domain, local + '@' + domain + '.com',
                                          local + '@example.com', local])})
    return cases
