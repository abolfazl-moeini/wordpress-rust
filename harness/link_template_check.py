"""link-template.php URL builders: permalinks, archive/feed/search links and
user_trailingslashit, compared with the pinned PHP under several permalink
structures. Suite id `link-template:urls`."""
import json
import os
import subprocess

STRUCTURES = ['', '/%postname%/', '/%year%/%monthnum%/%day%/%postname%/', '/archives/%post_id%',
              '/%category%/%postname%', '/index.php/%postname%/']


def calls():
    out = []
    for pid in list(range(1, 81)) + [99999]:
        for fn in ('get_permalink', 'get_post_permalink', 'get_the_permalink', 'get_page_link', '_get_page_link',
                   'get_attachment_link', 'get_post_comments_feed_link', 'get_preview_post_link'):
            out.append({'fn': fn, 'id': pid})
    for year in ('2020', '1999', '0001', '2038'):
        out.append({'fn': 'get_year_link', 'year': year})
        for month in (1, 9, 12):
            out.append({'fn': 'get_month_link', 'year': year, 'month': month})
            out.append({'fn': 'get_day_link', 'year': year, 'month': month, 'day': 5})
    for feed in ('', 'rss2', 'atom', 'rdf', 'rss', 'comments_rss2', 'comments_atom', 'bogus'):
        out.append({'fn': 'get_feed_link', 'feed': feed})
    for query in ('hello', 'a b', 'café ☃', 'x/y?z=1&w', '0', '%20', '<b>', 'a\\\\b', '1', '  '):
        out.append({'fn': 'get_search_link', 'query': query})
        for feed in ('', 'atom', 'rss2'):
            out.append({'fn': 'get_search_feed_link', 'query': query, 'feed': feed})
            out.append({'fn': 'get_search_comments_feed_link', 'query': query, 'feed': feed})
    for uid in (1, 2, 3, 4, 5, 6, 7, 8, 99999):
        out.append({'fn': 'get_author_feed_link', 'id': uid})
    for tax in ('category', 'post_tag', 'nav_menu', 'bogus'):
        for tid in (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 99999):
            out.append({'fn': 'get_term_feed_link', 'id': tid, 'taxonomy': tax})
    for tid in range(1, 13):
        out.append({'fn': 'get_category_feed_link', 'id': tid})
        out.append({'fn': 'get_tag_feed_link', 'id': tid})
    out.append({'fn': 'get_category_feed_link', 'id': 99999})
    for pt in ('post', 'page', 'attachment', 'revision', 'bogus', 'wp_block'):
        out.append({'fn': 'get_post_type_archive_link', 'post_type': pt})
        for feed in ('', 'atom'):
            out.append({'fn': 'get_post_type_archive_feed_link', 'post_type': pt, 'feed': feed})
    out.append({'fn': 'get_preview_post_link', 'id': 99999})
    for url in ('', 'http://example.org', 'http://example.org/', 'http://example.org/a//', '/x', 'a b'):
        for kind in ('', 'single', 'category', 'feed'):
            out.append({'fn': 'user_trailingslashit', 'url': url, 'type': kind})
    return out


def site_calls():
    out = []
    paths = ['', '0', '/', 'a', '/a/b?c=d#e', '//x', ' sp ', '../x', 'ünï/\u2603', 'wp-login.php']
    schemes = [None, '', '0', 'http', 'https', 'relative', 'admin', 'login', 'login_post', 'rpc', 'rest', 'bogus']
    for fn in ('site_url', 'get_site_url', 'network_site_url', 'home_url', 'get_home_url', 'network_home_url',
               'admin_url', 'get_admin_url', 'network_admin_url', 'user_admin_url', 'self_admin_url',
               'includes_url'):
        for path in paths:
            for scheme in schemes:
                out.append({'fn': fn, 'path': path, 'scheme': scheme})
    for path in paths:
        out.append({'fn': 'content_url', 'path': path})
        out.append({'fn': 'get_theme_file_uri', 'path': path})
        out.append({'fn': 'get_parent_theme_file_uri', 'path': path})
    urls = ['http://example.org/a', 'https://example.org', '//example.org/p', 'example.org/p', '/rel/x',
            '', '  http://example.org/ q ', 'ftp://example.org/f', 'HTTP://EXAMPLE.ORG/', '_a1://h/p?q',
            'http://h', 'http://h//a//b', 'https:///x', '\x0cx', 'http://h/ \n a']
    for url in urls:
        for scheme in schemes:
            out.append({'fn': 'set_url_scheme', 'url': url, 'scheme': scheme})
    return out


def misc_calls():
    out = []
    for pid in list(range(1, 81)) + [99999]:
        out.append({'fn': 'wp_force_plain_post_permalink', 'id': pid})
        out.append({'fn': 'get_privacy_policy_url', 'page': pid})
        out.append({'fn': 'get_the_privacy_policy_link', 'page': pid, 'before': '<p>', 'after': '</p>'})
        out.append({'fn': 'the_privacy_policy_link', 'page': pid, 'before': '[', 'after': ']'})
    out.append({'fn': 'get_privacy_policy_url', 'page': 0})
    out.append({'fn': 'get_the_privacy_policy_link', 'page': 0, 'before': 'b', 'after': 'a'})
    return out


def user_calls():
    out = []
    for user in range(0, 11):
        for uid in (0, 1, 2, 3, 5, 99999):
            out.append({'fn': 'get_edit_user_link', 'id': uid, 'user': user})
            out.append({'fn': 'get_edit_profile_url', 'id': uid, 'user': user})
        for path in ('', 'profile.php', 'a/b?c'):
            out.append({'fn': 'get_dashboard_url', 'id': user, 'path': path, 'user': user})
        for cid in list(range(1, 25)) + [99999]:
            for ctx_ in ('display', 'raw'):
                out.append({'fn': 'get_edit_comment_link', 'id': cid, 'context': ctx_, 'user': user})
        for tid in list(range(1, 13)) + [99999]:
            for tax in ('', 'category', 'post_tag', 'nav_menu', 'link_category', 'bogus'):
                out.append({'fn': 'get_edit_term_link', 'id': tid, 'taxonomy': tax, 'user': user})
                out.append({'fn': 'get_edit_tag_link', 'id': tid, 'taxonomy': tax or 'post_tag', 'user': user})
    return out


def nav_calls():
    out = []
    uris = ['/', '/?paged=2', '/?s=x&paged=3', '/page/2/', '/category/uncategorized/page/3/',
            '/index.php/page/2/', '/?cat=1', '/2020/05/', '/?p=1', '/a%20b/page/4', '/?x=1&paged=9#f']
    labels = [None, 'Older', 'A & B', '&laquo; Back', 'x &amp; y', '&#8212;', 'caf\u00e9 &foo']
    for uri in uris:
        for paged in (0, 1, 2, 3, 5):
            for max_ in (0, 1, 3, 6, 12):
                for single in (False, True):
                    env = {'uri': uri, 'paged': paged, 'max': max_, 'single': single, 'singular': single}
                    for fn in ('get_previous_posts_page_link', 'previous_posts'):
                        out.append({'fn': fn, **env})
                    for max_page in (0, 2, 4):
                        for fn in ('get_next_posts_page_link', 'next_posts'):
                            out.append({'fn': fn, 'max_page': max_page, **env})
                    for label in labels:
                        out.append({'fn': 'get_previous_posts_link', 'label': label, **env})
                        out.append({'fn': 'previous_posts_link', 'label': label, **env})
                        out.append({'fn': 'get_next_posts_link', 'label': label, 'max_page': 0, **env})
                        out.append({'fn': 'next_posts_link', 'label': label, 'max_page': 3, **env})
                    for nav in ({}, {'prev_text': 'Back', 'next_text': 'Fwd', 'screen': 'Nav & x', 'aria': '', 'class': 'c1 c2'},
                                {'mid_size': 0, 'before': '<i>', 'after': '</i>', 'aria': 'Lbl'}, {'mid_size': 3}):
                        for fn in ('get_the_posts_navigation', 'the_posts_navigation', 'get_the_posts_pagination',
                                   'the_posts_pagination'):
                            out.append({'fn': fn, **nav, **env})
                    for sep in ({}, {'sep': ' | '}, {'sep': 'a & b', 'prelabel': 'P', 'nxtlabel': 'N'}):
                        out.append({'fn': 'get_posts_nav_link', **sep, **env})
                        out.append({'fn': 'posts_nav_link', **sep, **env})
    return out


def adjacent_calls():
    out = []
    taxes = ('category', 'post_tag', 'bogus')
    for user in (0, 1, 2, 3):
        for post in list(range(1, 81)) + [99999]:
            base = {'post': post, 'user': user}
            for same, excluded, tax in ((False, '', 'category'), (True, '', 'category'), (True, '1', 'category'),
                                        (False, '2,3', 'category'), (True, '', 'post_tag'), (False, '', 'bogus')):
                env = {**base, 'same': same, 'excluded': excluded, 'taxonomy': tax}
                for fn in ('get_next_post', 'get_previous_post'):
                    out.append({'fn': fn, **env})
                # Logged-in boundary queries order by post_date alone, so equal dates tie
                # arbitrarily between databases; only the anonymous view is compared.
                for start in (True, False) if user == 0 else ():
                    out.append({'fn': 'get_boundary_post', 'start': start, **env})
                if user != 1 and (same or excluded):
                    continue
                for fn in ('get_next_post_link', 'get_previous_post_link', 'next_post_link', 'previous_post_link'):
                    out.append({'fn': fn, **env})
                    out.append({'fn': fn, 'format': '<p>%link</p>', 'link': 'T:%title D:%date', **env})
                for previous in (True, False):
                    out.append({'fn': 'get_adjacent_post_link', 'format': '[%link]', 'link': '%title %date',
                                'previous': previous, **env})
                    out.append({'fn': 'adjacent_post_link', 'format': '[%link]', 'link': '%title',
                                'previous': previous, **env})
                    out.append({'fn': 'get_adjacent_post_rel_link', 'title': '%title (%date)',
                                'previous': previous, **env})
                out.append({'fn': 'next_post_rel_link', **env})
                out.append({'fn': 'prev_post_rel_link', 'title': 'x %title', **env})
                out.append({'fn': 'adjacent_posts_rel_link', **env})
                out.append({'fn': 'get_the_post_navigation', **env})
                out.append({'fn': 'the_post_navigation', 'prev_text': 'Prev: %title', 'next_text': 'Next: %title',
                            'screen': 'Nav & more', 'aria': '', 'class': 'my class!', **env})
            out.append({'fn': 'adjacent_posts_rel_link_wp_head', **base, 'same': False})
    for links in ('', 'x', '<a href="#">y</a>'):
        for screen in ('', 'Screen', 'A & B'):
            for aria in ('', 'Aria "q"'):
                for cls in ('posts-navigation', 'a b%20c!', '', 'x_y-9'):
                    out.append({'fn': '_navigation_markup', 'links': links, 'screen': screen, 'aria': aria,
                                'class': cls, 'post': 1, 'user': 0, 'same': False})
    return out


def echo_calls():
    out = []
    for user in (0, 1, 2):
        for post in list(range(1, 81)) + [99999]:
            env = {'echo': True, 'post': post, 'user': user, 'id': 0}
            out.append({'fn': 'the_permalink', **env})
            for mode in ('id', 'TITLE', 'bogus'):
                out.append({'fn': 'permalink_anchor', 'mode': mode, **env})
            out.append({'fn': 'the_shortlink', 'text': '', 'before': '<p>', 'after': '</p>', **env})
            out.append({'fn': 'the_shortlink', 'text': 'Short', 'before': '', 'after': '', **env})
            for force in (False, True):
                out.append({'fn': 'get_delete_post_link', 'force': force, **env})
            for feed in ('', 'atom'):
                for text in ('', 'Feed'):
                    out.append({'fn': 'post_comments_feed_link', 'text': text, 'feed': feed, **env, 'id': post})
        for cid in list(range(1, 25)) + [99999]:
            for text in ('', 'Fix'):
                out.append({'fn': 'edit_comment_link', 'text': text, 'before': '[', 'after': ']', 'id': cid,
                            'echo': True, 'post': 1, 'user': user})
        for feed in ('', 'rss2', 'atom'):
            out.append({'fn': 'the_feed_link', 'text': 'A & B', 'feed': feed, 'echo': True, 'post': 1, 'user': user})
        for tid in list(range(1, 13)) + [99999]:
            for text in ('', 'Edit'):
                out.append({'fn': 'edit_term_link', 'text': text, 'before': '[', 'after': ']', 'id': tid,
                            'echo': True, 'post': 1, 'user': user})
                out.append({'fn': 'edit_tag_link', 'text': text, 'before': '<b>', 'after': '</b>', 'id': tid,
                            'echo': True, 'post': 1, 'user': user})
    return out


def canonical_calls():
    out = []
    for post in list(range(1, 60)) + [99999]:
        for queried in (False, True):
            for page, cpage in ((0, 0), (2, 0), (3, 0), (0, 2), (2, 3), (0, 1)):
                out.append({'fn': 'wp_get_canonical_url', 'post': post, 'queried': queried,
                            'page': page, 'cpage': cpage})
    return out


def preview_calls():
    cases = [
        ({'preview_id': 19, 'preview_nonce': 'abc123'}, ''),
        ({'preview': 'false', 'first': 'x', 'remove': False},
         'https://preview.example.test/view?remove=1&preview=old#part'),
        ({'flag': '', 'preview': False, 'category': [2, 5]}, '/preview?search=a%20b#fragment'),
        ({'keep': 'two', 'preview': 'no'}, '0'),
        ({}, '//preview.example.test/path'),
    ]
    return [
        {'fn': 'get_preview_post_link_with', 'id': pid, 'query_args': args, 'preview_link': link}
        for pid in [*range(1, 81), 99999]
        for args, link in cases
    ]

def cases(native, root, local, binary, config, selected):
    return (run_suite(native, root, local, binary, config, selected, 'link-template:urls',
                      [{'permalink_structure': s, 'calls': calls()} for s in STRUCTURES])
            + run_suite(native, root, local, binary, config, selected, 'link-template:preview-links',
                        [{'permalink_structure': s, 'calls': preview_calls()} for s in STRUCTURES[:2]])
            + run_suite(native, root, local, binary, config, selected, 'link-template:site-urls',
                        [{'permalink_structure': '', 'calls': site_calls()}])
            + run_suite(native, root, local, binary, config, selected, 'link-template:users',
                        [{'permalink_structure': '', 'calls': user_calls()}])
            + run_suite(native, root, local, binary, config, selected, 'link-template:posts-nav',
                        [{'permalink_structure': s, 'calls': nav_calls()} for s in STRUCTURES[:2] + STRUCTURES[5:]])
            + run_suite(native, root, local, binary, config, selected, 'link-template:adjacent',
                        [{'permalink_structure': s, 'calls': adjacent_calls()} for s in STRUCTURES[:2]])
            + run_suite(native, root, local, binary, config, selected, 'link-template:echo',
                        [{'permalink_structure': s, 'calls': echo_calls()} for s in STRUCTURES[:2]])
            + run_suite(native, root, local, binary, config, selected, 'link-template:canonical',
                        [{'permalink_structure': s, 'calls': canonical_calls()} for s in STRUCTURES[:2]])
            + run_suite(native, root, local, binary, config, selected, 'link-template:misc',
                        [{'permalink_structure': s, 'calls': misc_calls()} for s in STRUCTURES[:2]]))


def run_suite(native, root, local, binary, config, selected, suite, corpus):
    if selected is not None and selected != suite:
        return []
    shared = corpus[0]['calls']
    inputs = local / f'link-template-{os.getpid()}.json'
    inputs.write_text(json.dumps(corpus))
    original = native.wp('option', 'get', 'permalink_structure', check_missing=True) or ''
    try:
        expected = []
        for program in corpus:
            native.wp('option', 'update', 'permalink_structure', program['permalink_structure'])
            one = local / f'link-template-one-{os.getpid()}.json'
            one.write_text(json.dumps([program]))
            try:
                expected.extend(json.loads(native.wp('eval-file', str(root / 'harness/php/link-template-check.php'), str(one))))
            finally:
                one.unlink(missing_ok=True)
        native.wp('option', 'update', 'permalink_structure', original)
        result = subprocess.run([str(binary), 'link-template-check', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=300)
    finally:
        inputs.unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError('Link template probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = []
    skipped = 0
    for program, want, got in zip(corpus, expected, actual):
        for step, a, b in zip(program['calls'], want, got):
            if a == '__skip__':
                skipped += 1
                continue
            if a != b:
                differences.append({'structure': program['permalink_structure'], 'call': step,
                                    'reference': a, 'wprs': b})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    return [{'id': suite, 'kind': 'link-template', 'passed': not differences,
             'programs': len(corpus) * len(shared),
             'skipped_undefined': skipped,
             'nonempty_reference': sum(1 for w in expected for x in w if x not in ('', False)), 'differences': differences[:3000]}]
