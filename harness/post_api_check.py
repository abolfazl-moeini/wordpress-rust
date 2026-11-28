"""post.php functions that read (or write) the posts tables, compared with the
pinned PHP on connection-local temporary tables that shadow posts and
postmeta on both sides, so the data is generated and nothing persists.
Suite id `post-api:reads`. Each call is `{fn, args}`; results are transported
like the golden vectors (objects as arrays starting with `__class`). A call the
port refuses counts as a difference."""
import json
import os
import random
import subprocess

SEED = 20261126
B = 100000  # IDs far above the fixture's, so term relationships never collide


def esc(s):
    return "'" + s.replace('\\', '\\\\').replace("'", "\\'") + "'"


def dataset(rng, templates=False):
    def stamp(lo=2018, hi=2025):
        return '%04d-%02d-%02d %02d:%02d:%02d' % (rng.randint(lo, hi), rng.randint(1, 12), rng.randint(1, 28),
                                                rng.randint(0, 23), rng.randint(0, 59), rng.randint(0, 59))

    rows = []
    info = []

    def add(pid, title, name, status='publish', ptype='post', parent=0, mime='', author=1, order=0, content='',
            excerpt='', comment_count=0):
        date = stamp()
        mod = stamp(2024, 2025)
        info.append({'id': pid, 'type': ptype, 'status': status, 'parent': parent, 'mime': mime})
        rows.append(
            f"({B + pid},{author},{esc(date)},{esc(date)},{esc(content)},{esc(title)},{esc(excerpt)},{esc(status)},"
            f"'open','open','',{esc(name)},'','',{esc(mod)},{esc(mod)},'',{B + parent if parent else 0},"
            f"{esc('http://example.test/?p=' + str(B + pid))},{order},{esc(ptype)},{esc(mime)},{comment_count})")

    pages = [(1, 'About', 'about', 'publish', 0), (2, 'Team', 'team', 'publish', 1),
             (3, 'History', 'history', 'publish', 1), (4, 'Contact', 'contact', 'publish', 0),
             (5, 'Team', 'team', 'publish', 4), (6, 'Bio', 'bio', 'publish', 2),
             (7, 'Draft page', 'draft-page', 'draft', 0), (8, 'Private page', 'private-page', 'private', 0),
             (9, 'Sub', 'sub', 'publish', 5), (10, 'Ünï cödé', '%c3%bcn%c3%af-c%c3%b6d%c3%a9', 'publish', 0),
             (11, 'About', 'about', 'publish', 4), (12, 'Trash', 'trash-page__trashed', 'trash', 0),
             (13, 'Orphan', 'orphan', 'publish', 999), (14, 'Loop', 'loop', 'publish', 15),
             (15, 'Loop 2', 'loop-2', 'publish', 14)]
    for pid, title, name, status, parent in pages:
        add(pid, title, name, status, 'page', parent, order=pid % 4, content='Page ' + title)
    statuses = ['publish'] * 6 + ['draft', 'pending', 'private', 'future', 'trash', 'auto-draft']
    for pid in range(20, 56):
        add(pid, rng.choice(['Alpha post', 'Beta', 'gamma', 'Delta & Co', "O'Neil", 'Zeta ' + str(pid), 'Éclair']) + str(pid % 7),
            'post-%d' % pid, rng.choice(statuses), 'post', rng.choice([0, 0, 0, 1, 20]), author=rng.randint(1, 3),
            order=rng.randint(0, 3), content=rng.choice(['hello world', 'lorem ipsum dolor', 'the quick fox', '', 'a<!--nextpage-->b', 'p1\n<!--nextpage-->\np2<!--nextpage-->p3', '<!--nextpage-->start', 'x<!-- wp:nextpage -->y<!-- /wp:nextpage -->z']),
            excerpt=rng.choice(['', 'short']), comment_count=rng.randint(0, 5))
    mimes = ['image/jpeg', 'image/png', 'image/gif', 'application/pdf', 'audio/mpeg', 'video/mp4', 'text/plain', '']
    for pid in range(60, 78):
        add(pid, 'Attachment %d' % pid, 'img-%d' % pid, rng.choice(['inherit', 'inherit', 'inherit', 'trash', 'private']),
            'attachment', rng.choice([0, 1, 2, 20, 21]), rng.choice(mimes), author=rng.randint(1, 2))
    for pid in range(80, 83):
        add(pid, 'Revision %d' % pid, '%d-revision-v1' % (pid - 60), 'inherit', 'revision', 20)
    for pid in range(85, 90):
        add(pid, 'Book %d' % pid, 'book-%d' % pid, rng.choice(['publish', 'draft']), 'book', 0)
    meta = []
    for pid in range(20, 56):
        if rng.random() < .6:
            meta.append(f"({B + pid},'color',{esc(rng.choice(['red', 'blue', 'green']))})")
        if rng.random() < .4:
            meta.append(f"({B + pid},'rating',{esc(str(rng.randint(1, 5)))})")
    for pid in range(20, 32):
        if rng.random() < .6:
            meta.append(f"({B + pid},'_wp_old_slug',{esc(rng.choice(['old-a', 'old-b', 'post-%d' % (pid + 1)]))})")
        if rng.random() < .6:
            meta.append(f"({B + pid},'_wp_old_date',{esc('%04d-%02d-%02d' % (rng.choice([2020, 2021]), rng.choice([1, 2]), rng.choice([1, 5, 9])))})")
    if templates:  # page templates; the write suite trashes pages, which a template would refuse
        meta.append(f"({B + 2},'_wp_page_template','tpl/wide.php')")
        meta.append(f"({B + 4},'_wp_page_template','default')")
    setup = []
    for table in ('posts', 'postmeta'):
        setup.append(f'CREATE TEMPORARY TABLE {{prefix}}api_probe_{table} LIKE {{prefix}}{table}')
        setup.append(f'ALTER TABLE {{prefix}}api_probe_{table} RENAME TO {{prefix}}{table}')
    setup.append('INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,'
                 'post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,'
                 'post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,'
                 'comment_count) VALUES ' + ','.join(rows))
    setup.append('INSERT INTO {prefix}postmeta (post_id,meta_key,meta_value) VALUES ' + ','.join(meta))
    return setup, info


def mask(value):
    """Current-time stamps (written by the call itself) differ between the two runs."""
    import datetime
    import re
    today = datetime.datetime.utcnow()
    near = {(today + datetime.timedelta(days=d)).strftime('%Y-%m-%d') for d in (-4, -3, -2, -1, 0, 1)}
    text = json.dumps(value, sort_keys=True)
    # transported strings are hex: decode, mask, re-encode only for datetime-looking cells
    def cell(match):
        raw = bytes.fromhex(match.group(1)).decode('utf8', 'replace')
        if re.fullmatch(r'(\d{4}-\d\d-\d\d) \d\d:\d\d:\d\d', raw) and raw[:10] in near:
            return '"bytes": "<now>"'
        if re.fullmatch(r'\d{10}', raw) and abs(int(raw) - today.timestamp()) < 400000:
            return '"bytes": "<now>"'
        if re.fullmatch(r'\$wp\$2y\$10\$[./A-Za-z0-9]{53}', raw) and raw != '$wp$2y$10$y4l6RoXqKeFhxsLK/f6s0uMEsB9qWaLEYZSBwfyUeR.ctKZMTr10W':
            return '"bytes": "<hash>"'
        m = re.fullmatch(r'(\d{10}):(\$generic\$[A-Za-z0-9_-]+)', raw)
        if m and abs(int(m.group(1)) - today.timestamp()) < 400000:
            return '"bytes": "<now>:' + m.group(2) + '"'
        return match.group(0)
    return re.sub(r'"bytes": "([0-9a-f]*)"', cell, text)


def get_posts_args(rng):
    keys = {
        'numberposts': [-1, 0, 1, 3, 10, '2', 'x'],
        'posts_per_page': [2, 5, -1],
        'orderby': ['date', 'title', 'ID', 'modified', 'menu_order', 'name', 'author', 'parent', 'type', 'none',
                    'comment_count', 'post__in', 'title menu_order', 'meta_value', 'meta_value_num', 'bogus', 'post_date'],
        'order': ['ASC', 'DESC', 'asc', 'bogus'],
        'post_type': ['post', 'page', 'attachment', 'any', ['post', 'page'], 'book', 'revision', 'nope'],
        'post_status': ['publish', 'draft', 'any', 'private', 'trash', 'inherit', ['publish', 'draft'],
                        'publish,draft', 'future', 'auto-draft'],
        'include': [[B + 20, B + 21, B + 22], '%d,%d,x,%d' % (B + 20, B + 21, B + 20), [B + 1, B + 2], [99999], '0'],
        'exclude': [[B + 20, B + 21], '%d,%d' % (B + 22, B + 23), [B + 1]],
        'offset': [0, 2, 5],
        'post_parent': [0, B + 1, B + 4, B + 20, 999],
        'author': [1, 2, 3, '1,2', -1],
        's': ['alpha', 'hello world', '"lorem ipsum"', '-beta', 'zeta'],
        'name': ['post-21', 'about', 'nope'],
        'meta_key': ['color', 'rating', 'nope'],
        'meta_value': ['red', 'blue', '3'],
        'paged': [1, 2],
        'year': [2020, 2024],
        'monthnum': [3, 11],
        'suppress_filters': [True, False],
        'category': [0, 1],
        'menu_order': [0, 2],
        'post_mime_type': ['image', 'image/jpeg', 'application/pdf'],
        'post__in': [[B + 20, B + 30, B + 40]],
        'post__not_in': [[B + 20, B + 30]],
        'meta_query': [[{'key': 'color', 'value': 'red'}], [{'key': 'rating', 'value': 3, 'compare': '>='}]],
        'date_query': [[{'year': 2022}], [{'after': '2023-01-01', 'before': '2025-01-01'}]],
        'ignore_sticky_posts': [False],
        'no_found_rows': [False],
    }
    args = {}
    for key in rng.sample(list(keys), rng.randint(0, 5)):
        args[key] = rng.choice(keys[key])
    return args


def calls(rng):
    out = [{'fn': 'get_posts', 'args': [None]}, {'fn': 'get_posts', 'args': [{}]}, {'fn': 'get_posts', 'args': [[]]},
           {'fn': 'get_posts', 'args': ['post_type=page&numberposts=3']}, {'fn': 'get_posts', 'args': ['']}]
    for _ in range(220):
        out.append({'fn': 'get_posts', 'args': [get_posts_args(rng)]})
    for _ in range(40):
        out.append({'fn': 'wp_get_recent_posts', 'args': [get_posts_args(rng), rng.choice(['ARRAY_A', 'OBJECT'])]})
    out.append({'fn': 'wp_get_recent_posts', 'args': [{}, 'OBJECT']})
    out.append({'fn': 'wp_get_recent_posts', 'args': [{'numberposts': 2}]})
    for arg in (B + 1, B + 4, B + 5, B + 20, 99, str(B + 1), ' %d' % (B + 4), {'post_parent': B + 1, 'post_type': 'page'},
                {'post_parent': B + 20, 'numberposts': 2}, {'post_type': 'attachment', 'post_parent': B + 1},
                'post_parent=%d&post_type=page' % (B + 4), {}, '', 0, None,
                {'post_parent': 0, 'post_type': 'page', 'orderby': 'menu_order'}):
        for output in ('OBJECT', 'ARRAY_A', 'ARRAY_N'):
            out.append({'fn': 'get_children', 'args': [arg, output]})
    out.append({'fn': 'get_children', 'args': ['', 'OBJECT', B + 4]})
    out.append({'fn': 'get_children', 'args': [0, 'ARRAY_A', B + 1]})
    paths = ['about', 'about/team', 'about/team/bio', 'contact/team', 'team', 'contact/about', '/about/', 'About',
             'ABOUT/Team', 'ünï cödé', '%c3%bcn%c3%af-c%c3%b6d%c3%a9', 'about%2Fteam', 'about team', '', '/', 'a//b',
             'trash-page', 'draft-page', 'private-page', 'sub', 'contact/team/sub', 'orphan', 'loop', 'loop-2',
             'img-60', 'book-85', 'post-21', 'about/history', 'contact/about/', 'ab%20out', "o'neil", 'a b/c']
    for path in paths:
        for post_type in ('page', 'post', 'attachment', 'book', ['page', 'post'], ['page']):
            out.append({'fn': 'get_page_by_path', 'args': [path, rng.choice(['OBJECT', 'ARRAY_A', 'ARRAY_N']), post_type]})
        out.append({'fn': 'get_page_by_path', 'args': [path]})
    posts_ids = [B + i for i in (20, 21, 22, 30)]
    page_ids = [B + 1, B + 2, B + 4]
    att_ids = [B + 60, B + 61]
    for name in ('clean_post_cache', 'update_post_caches', 'update_post_author_caches', 'update_post_parent_caches', '_prime_post_caches', '_prime_post_parent_id_caches'):
        for ids in (posts_ids[:2], posts_ids, page_ids, att_ids + posts_ids[:1], [B + 20, 999999], [], page_ids + posts_ids[:1]):
            for opts in ({}, {'prep': ids[:2], 'pages': True}, {'prep': posts_ids, 'probe': page_ids}, {'term': False}, {'meta': False},
                         {'type': 'any'}, {'type': ['post', 'page']}, {'type': ''}, {'term': False, 'meta': False, 'prep': ids},
                         {'preparent': ids[:1]}, {'preparent': ids[1:], 'prep': ids[:1]}):
                out.append({'fn': 'cache_op', 'args': [name, ids, opts]})
    for _ in range(80):
        args = get_posts_args(rng)
        if rng.random() < .3:
            args['post_name__in'] = rng.choice([['b', 'a', 'a'], ['x'], [], ['10', '9']])
        if rng.random() < .3:
            args['post_parent__in'] = rng.choice([['3', 1, -2, 1], [], [5]])
        if rng.random() < .2:
            args.update({'cache_results': True, 'fields': 'ids', 'lazy_load_term_meta': False, 'update_post_meta_cache': False, 'suppress_filters': True})
        out.append({'fn': 'generate_cache_key', 'args': [args, rng.choice(['SELECT 1', 'SELECT * FROM x WHERE a LIKE "%b%"', '']), rng.random() < .3, rng.random() < .3]})
    out.append({'fn': 'get_all_page_ids', 'args': []})
    for kind in ('attachment', 'post', 'page', 'nope', '', 'book'):
        out.append({'fn': 'get_available_post_mime_types', 'args': [kind]})
    out.append({'fn': 'get_available_post_mime_types', 'args': []})
    for mime in ('', 'image', 'image/jpeg', ['image', 'application/pdf'], 'image/*', 'application', 'audio,video',
                 'image/jpeg,text/plain', '!image', 'nope', ['image/png'], 0, None):
        out.append({'fn': 'wp_count_attachments', 'args': [mime]})
    for tz in ('server', 'gmt', 'blog', 'GMT', 'Blog', 'foo', ''):
        for field in ('date', 'modified', 'bogus'):
            for post_type in ('any', 'post', 'page', 'POST', 'book', 'bad type!', 'attachment'):
                out.append({'fn': '_get_last_post_time', 'args': [tz, field, post_type]})
        for post_type in ('any', 'post', 'page', 'book', 'nope'):
            out.append({'fn': 'get_lastpostdate', 'args': [tz, post_type]})
            out.append({'fn': 'get_lastpostmodified', 'args': [tz, post_type]})
    out.append({'fn': 'get_lastpostdate', 'args': []})
    out.append({'fn': 'get_lastpostmodified', 'args': []})
    # WP_Meta_Query: get_clauses, get_sql_clauses, has_or_relation, get_meta_sql, meta_query_find_compatible_table_alias
    mq_and = [{'key': 'color', 'value': 'red'}, {'key': 'rating', 'value': 3, 'compare': '>=', 'type': 'NUMERIC'}]
    mq_or = {'relation': 'OR', 'c1': {'key': 'color', 'value': 'red'}, 'c2': {'key': 'color', 'value': 'blue'}}
    out.append({'fn': 'meta_query_op', 'args': ['has_or_relation', mq_and]})
    out.append({'fn': 'meta_query_op', 'args': ['has_or_relation', mq_or]})
    out.append({'fn': 'meta_query_op', 'args': ['get_clauses', mq_or]})
    out.append({'fn': 'meta_query_op', 'args': ['get_sql_clauses', mq_and]})
    out.append({'fn': 'meta_query_op', 'args': ['get_sql_clauses', mq_or]})
    out.append({'fn': 'meta_query_op', 'args': ['get_sql', mq_and], 'counts': ['get_meta_sql@99', 'meta_query_find_compatible_table_alias@99']})
    out.append({'fn': 'meta_query_op', 'args': ['get_sql', mq_or], 'counts': ['get_meta_sql@99', 'meta_query_find_compatible_table_alias@99']})
    out.append({'fn': 'meta_query_op', 'args': ['get_sql', mq_and], 'filters': {'get_meta_sql': {'join': ' /*j*/', 'where': ' AND 1=1'}}})
    # WP_Date_Query: get_sql_clauses, get_sql_for_subquery
    dq1 = [{'year': 2024, 'monthnum': 5}]
    dq2 = {'relation': 'OR', 0: {'year': 2022}, 1: {'after': '2023-01-01', 'before': '2024-06-01'}}
    out.append({'fn': 'date_query_op', 'args': ['get_sql_clauses', dq1]})
    out.append({'fn': 'date_query_op', 'args': ['get_sql_clauses', dq2]})
    out.append({'fn': 'date_query_op', 'args': ['get_sql_for_subquery', dq1, {'year': 2024, 'monthnum': 5}]})
    out.append({'fn': 'date_query_op', 'args': ['get_sql_for_subquery', dq1, {'dayofweek': 2}]})
    # post-thumbnail-template.php: get_the_post_thumbnail (+4 hooks), get_the_post_thumbnail_url (+hook),
    # the_post_thumbnail_url, get_the_post_thumbnail_caption, the_post_thumbnail_caption (+hook), update_post_thumbnail_cache
    thumb_hooks = ['post_thumbnail_size@99', 'begin_fetch_post_thumbnail_html@99', 'end_fetch_post_thumbnail_html@99', 'post_thumbnail_html@99']
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail', B + 20, 'full'], 'counts': thumb_hooks})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail', B + 21, 'full'], 'counts': thumb_hooks})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail', 999999, 'full'], 'counts': thumb_hooks})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail', B + 20, 'full'], 'filters': {'post_thumbnail_html': '<img>custom</img>'}})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail_url', B + 20, 'full'], 'counts': ['post_thumbnail_url@99']})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail_url', B + 21, 'full'], 'counts': ['post_thumbnail_url@99']})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail_url', B + 20, 'full'], 'filters': {'post_thumbnail_url': 'http://cdn.test/t.jpg'}})
    out.append({'fn': 'post_thumbnail_op', 'args': ['the_post_thumbnail_url', B + 20, 'full']})
    out.append({'fn': 'post_thumbnail_op', 'args': ['the_post_thumbnail_url', B + 21, 'full']})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail_caption', B + 20]})
    out.append({'fn': 'post_thumbnail_op', 'args': ['get_the_post_thumbnail_caption', B + 21]})
    out.append({'fn': 'post_thumbnail_op', 'args': ['the_post_thumbnail_caption', B + 20], 'counts': ['the_post_thumbnail_caption@99']})
    out.append({'fn': 'post_thumbnail_op', 'args': ['the_post_thumbnail_caption', B + 20], 'filters': {'the_post_thumbnail_caption': 'Filtered caption'}})
    out.append({'fn': 'post_thumbnail_op', 'args': ['update_post_thumbnail_cache', [B + 20, B + 21]]})
    # WP_Network_Query: __construct, parse_query, query, get_networks, get_network_ids, set_found_networks,
    # get_search_sql, parse_orderby, parse_order + 6 hooks
    nq_hooks = ['parse_network_query@99', 'pre_get_networks@99', 'networks_pre_query@99', 'networks_clauses@99', 'found_networks_query@99', 'the_networks@99']
    for qargs in (
        {'fields': 'ids'},
        {'fields': 'ids', 'orderby': 'domain', 'order': 'DESC'},
        {'fields': 'ids', 'orderby': 'domain_length', 'order': 'ASC'},
        {'fields': 'ids', 'orderby': 'path_length', 'order': 'DESC'},
        {'fields': 'ids', 'orderby': 'none'},
        {'fields': 'ids', 'network__in': [3, 1], 'orderby': 'network__in'},
        {'fields': 'ids', 'network__not_in': [2]},
        {'fields': 'ids', 'domain': 'alpha.test'},
        {'fields': 'ids', 'domain__in': ['example.org', 'beta.test']},
        {'fields': 'ids', 'domain__not_in': ['alpha.test']},
        {'fields': 'ids', 'path': '/blog/'},
        {'fields': 'ids', 'path__in': ['/', '/sub/']},
        {'fields': 'ids', 'path__not_in': ['/blog/']},
        {'fields': 'ids', 'search': 'test'},
        {'fields': 'ids', 'number': 2, 'offset': 1, 'no_found_rows': False},
        {'count': True},
        {'count': True, 'search': 'test'},
        {'fields': ''},
    ):
        out.append({'fn': 'network_query_op', 'args': ['query', qargs], 'counts': nq_hooks})
    out.append({'fn': 'network_query_op', 'args': ['query', {'fields': 'ids'}], 'filters': {'networks_pre_query': [99]}})
    out.append({'fn': 'network_query_op', 'args': ['parse_order', ['ASC', 'asc', 'DESC', 'invalid', '']]})
    out.append({'fn': 'network_query_op', 'args': ['parse_orderby', ['id', 'domain', 'path', 'domain_length', 'path_length', 'bogus']]})
    out.append({'fn': 'network_query_op', 'args': ['get_search_sql', 'foo_bar%', ['domain', 'path']]})
    # WP_Site_Query: all 17 symbols (class, 9 methods, 7 hooks)
    sq_hooks = ['parse_site_query@99', 'pre_get_sites@99', 'sites_pre_query@99', 'site_search_columns@99', 'sites_clauses@99', 'found_sites_query@99', 'the_sites@99']
    for qargs in (
        {'fields': 'ids'},
        {'fields': 'ids', 'ID': 2},
        {'fields': 'ids', 'site__in': [3, 1], 'orderby': 'site__in'},
        {'fields': 'ids', 'site__not_in': [2]},
        {'fields': 'ids', 'network_id': 1},
        {'fields': 'ids', 'network__in': [2, 1], 'orderby': 'network__in'},
        {'fields': 'ids', 'network__not_in': [2]},
        {'fields': 'ids', 'domain': 'alpha.test'},
        {'fields': 'ids', 'domain__in': ['example.org', 'beta.test']},
        {'fields': 'ids', 'domain__not_in': ['alpha.test']},
        {'fields': 'ids', 'path': '/blog/'},
        {'fields': 'ids', 'path__in': ['/', '/sub/']},
        {'fields': 'ids', 'path__not_in': ['/blog/']},
        {'fields': 'ids', 'public': 1},
        {'fields': 'ids', 'archived': 1},
        {'fields': 'ids', 'mature': 0, 'spam': 0, 'deleted': 0},
        {'fields': 'ids', 'lang_id': 2},
        {'fields': 'ids', 'lang__in': [1, 2]},
        {'fields': 'ids', 'lang__not_in': [2]},
        {'fields': 'ids', 'search': 'test'},
        {'fields': 'ids', 'search': 'a*test', 'search_columns': ['domain']},
        {'fields': 'ids', 'orderby': 'domain', 'order': 'DESC'},
        {'fields': 'ids', 'orderby': 'domain_length', 'order': 'ASC'},
        {'fields': 'ids', 'orderby': 'path_length', 'order': 'DESC'},
        {'fields': 'ids', 'orderby': 'network_id', 'order': 'DESC'},
        {'fields': 'ids', 'orderby': 'none'},
        {'fields': 'ids', 'number': 2, 'offset': 1, 'no_found_rows': False},
        {'fields': 'ids', 'meta_key': 'tier', 'meta_value': 'pro'},
        {'fields': 'ids', 'meta_query': [{'key': 'tier', 'value': 'pro'}], 'orderby': 'meta_value'},
        {'fields': 'ids', 'date_query': [{'column': 'wp_blogs.registered', 'after': '2022-06-01'}]},
        {'count': True},
        {'count': True, 'public': 1},
        {'fields': ''},
    ):
        out.append({'fn': 'site_query_op', 'args': ['query', qargs], 'counts': sq_hooks})
    out.append({'fn': 'site_query_op', 'args': ['query', {'fields': 'ids'}], 'filters': {'sites_pre_query': [77]}})
    out.append({'fn': 'site_query_op', 'args': ['parse_order', ['ASC', 'asc', 'DESC', 'invalid', '']]})
    out.append({'fn': 'site_query_op', 'args': ['parse_orderby', ['id', 'domain', 'path', 'network_id', 'domain_length', 'path_length', 'registered', 'last_updated', 'public', 'archived', 'mature', 'spam', 'deleted', 'bogus']]})
    out.append({'fn': 'site_query_op', 'args': ['get_search_sql', 'foo_bar%', ['domain', 'path']]})
    out.append({'fn': 'site_query_op', 'args': ['get_search_sql', 'foo*bar', ['domain']]})
    # WP_Site: all 10 symbols (class, 7 methods, blog_details + site_details hooks)
    out.append({'fn': 'wp_site_op', 'args': ['get_instance', 1]})
    out.append({'fn': 'wp_site_op', 'args': ['get_instance', 0]})
    out.append({'fn': 'wp_site_op', 'args': ['get_instance', 999]})
    out.append({'fn': 'wp_site_op', 'args': ['props', {'blog_id': '1', 'domain': 'example.org', 'path': '/', 'site_id': '1'}]})
    out.append({'fn': 'wp_site_op', 'args': ['get_details', 1], 'counts': ['blog_details@99', 'site_details@99']})
    # WP_Network: all 13 symbols (class, 9 methods, 3 hooks)
    out.append({'fn': 'wp_network_op', 'args': ['get_instance', 1]})
    out.append({'fn': 'wp_network_op', 'args': ['get_instance', 0]})
    out.append({'fn': 'wp_network_op', 'args': ['get_instance', 999]})
    out.append({'fn': 'wp_network_op', 'args': ['props', {'id': 1, 'domain': 'www.example.org', 'path': '/'}]})
    out.append({'fn': 'wp_network_op', 'args': ['props', {'id': 2, 'domain': 'https://www.sub.test:8080/x', 'path': '/'}]})
    out.append({'fn': 'wp_network_op', 'args': ['get_main_site_id', {'id': 1, 'domain': 'example.org', 'path': '/', 'blog_id': '3'}], 'counts': ['pre_get_main_site_id@99']})
    out.append({'fn': 'wp_network_op', 'args': ['get_main_site_id', {'id': 1, 'domain': 'example.org', 'path': '/'}], 'filters': {'pre_get_main_site_id': 12}, 'counts': ['pre_get_main_site_id@99']})
    out.append({'fn': 'wp_network_op', 'args': ['get_by_path', 'example.org', '/foo/bar/'], 'counts': ['network_by_path_segments_count@99', 'pre_get_network_by_path@99']})
    out.append({'fn': 'wp_network_op', 'args': ['get_by_path', 'alpha.test', '/blog/post/'], 'counts': ['network_by_path_segments_count@99', 'pre_get_network_by_path@99']})
    out.append({'fn': 'wp_network_op', 'args': ['get_by_path', 'alpha.test', '/blog/post/', 1], 'counts': ['network_by_path_segments_count@99', 'pre_get_network_by_path@99']})
    out.append({'fn': 'wp_network_op', 'args': ['get_by_path', 'unknown.invalid', '/']})
    out.append({'fn': 'wp_network_op', 'args': ['get_by_path', 'example.org', '/'], 'filters': {'pre_get_network_by_path': False}})
    # WP_Post_Type REST controller getters: get_rest_controller, get_revisions_rest_controller, get_autosave_rest_controller
    for pt in ('post', 'page', 'attachment', 'revision', 'nav_menu_item', 'wp_block', 'wp_template', 'wp_global_styles', 'nonexistent'):
        out.append({'fn': 'post_type_rest_op', 'args': [pt]})
    # revision.php: _show_post_preview
    out.append({'fn': 'revision_extra_op', 'args': ['_show_post_preview', 1, B + 20, 'missing']})
    out.append({'fn': 'revision_extra_op', 'args': ['_show_post_preview', 1, B + 20, 'valid']})
    out.append({'fn': 'revision_extra_op', 'args': ['_show_post_preview', 1, B + 20, 'bad']})
    return out


COPIED = ('terms', 'term_taxonomy', 'termmeta', 'options')
EMPTY = ('term_relationships', 'comments', 'commentmeta')


def write_setup(rng):
    setup, info = dataset(rng)
    for table in COPIED:
        setup.append(f'CREATE TEMPORARY TABLE {{prefix}}api_probe_{table} LIKE {{prefix}}{table}')
        setup.append(f'INSERT INTO {{prefix}}api_probe_{table} SELECT * FROM {{prefix}}{table}')
        setup.append(f'ALTER TABLE {{prefix}}api_probe_{table} RENAME TO {{prefix}}{table}')
    for table in EMPTY:
        setup.append(f'CREATE TEMPORARY TABLE {{prefix}}api_probe_{table} LIKE {{prefix}}{table}')
        setup.append(f'ALTER TABLE {{prefix}}api_probe_{table} RENAME TO {{prefix}}{table}')
    # Fixed posts for the trashed-suffix and trashed-comment functions.
    fixed = [(200, 'Cmt', 'cmt-200', 'publish', 'post'), (201, 'Cmt', 'cmt-201', 'publish', 'post'),
             (202, 'Cmt', 'cmt-202', 'draft', 'post'), (203, 'Cmt', 'cmt-203', 'publish', 'page'),
             (206, 'Long', 'x' * 200, 'publish', 'post'), (207, 'Long', '%e4%bd%a0' * 30, 'publish', 'post'),
             (208, 'Plain', 'plain', 'publish', 'post'), (209, 'Dup', 'dup-slug', 'trash', 'post'),
             (210, 'Dup', 'dup-slug', 'trash', 'page'), (211, 'Dup', 'dup-slug', 'publish', 'post'),
             (212, 'Dup', 'dup-slug', 'trash', 'attachment'), (213, 'Done', 'gone__trashed', 'trash', 'post'),
             (214, 'Pic', 'pic', 'inherit', 'attachment', 'image/jpeg'), (215, 'Pdf', 'pdf', 'inherit', 'attachment', 'application/pdf'),
             (216, 'Fut', 'fut', 'future', 'post'), (217, 'Ping', 'ping', 'draft', 'post'), (218, 'Guid', 'guid-empty', 'draft', 'post'),
             (900, 'Twin', 'twin', 'publish', 'post'), (904, 'Soon', 'soon', 'draft', 'post'), (905, 'Soon page', 'soon-page', 'draft', 'page'), (901, 'Twin', 'twin', 'trash', 'post'), (902, 'Pair', 'pair', 'publish', 'post'), (903, 'Pair', 'pair', 'trash', 'post'),
             (219, 'Talk', 'talk', 'publish', 'post'), (220, 'Talk2', 'talk-2', 'draft', 'post'), (221, 'Talk3', 'talk-3', 'publish', 'page'), (222, 'Keep', 'keep', 'publish', 'post'),
             (223, 'Target', 'target', 'publish', 'post'), (224, 'Target2', 'target-2', 'publish', 'post'), (225, 'Target3', 'target-3', 'publish', 'post'),
             (230, 'Link', 'link', 'publish', 'nav_menu_item'), (231, 'To post', '231', 'publish', 'nav_menu_item'),
             (232, 'To post b', '232', 'publish', 'nav_menu_item'), (233, 'To item', '233', 'publish', 'nav_menu_item'),
             (234, 'To post c', '234', 'draft', 'nav_menu_item'), (235, 'To cat', '235', 'publish', 'nav_menu_item'),
             (236, 'Link b', '236', 'publish', 'nav_menu_item'), (237, 'Link c', '237', 'publish', 'nav_menu_item'),
             (238, 'Link d', '238', 'publish', 'nav_menu_item')]
    values = ','.join(
        f"({B + pid},1,'2022-01-01 00:00:00','2022-01-01 00:00:00','',{esc(title)},'',{esc(status)},'open','open','',"
        f"{esc(name)},'','','2022-01-02 00:00:00','2022-01-02 00:00:00','',0,{esc('http://example.test/?p=%d' % (B + pid))},0,"
        f"{esc(ptype)},{esc((rest or [''])[0])},0)" for pid, title, name, status, ptype, *rest in fixed)
    setup.append('INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,'
                 'post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,'
                 'post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,'
                 'comment_count) VALUES ' + values)
    setup.append("UPDATE {prefix}posts SET post_date = '2030-05-06 07:08:09', post_date_gmt = '2030-05-06 07:08:09' WHERE ID = %d" % (B + 216))
    setup.append("UPDATE {prefix}posts SET to_ping = 'http://a.test/ping\nnot-a-url  https://b.test/x?y=1 ftp://c.test/' WHERE ID = %d" % (B + 217))
    setup.append("UPDATE {prefix}posts SET guid = '' WHERE ID IN (%d, %d)" % (B + 216, B + 218))
    setup.append("INSERT INTO {prefix}postmeta (post_id,meta_key,meta_value) VALUES (%d,'_wp_page_template','templates/wide.php'),(%d,'_wp_page_template','default'),"
                 "(%d,'extra','one'),(%d,'extra','two'),(%d,'Mixed','c')" % (B + 215, B + 214, B + 215, B + 215, B + 214))
    # A nav_menu with menu items: custom links, items pointing at posts, at a menu item and at a term.
    setup.append("INSERT INTO {prefix}terms (term_id,name,slug,term_group) VALUES (7001,'Probe Menu','probe-menu',0)")
    setup.append("INSERT INTO {prefix}term_taxonomy (term_taxonomy_id,term_id,taxonomy,description,parent,count) VALUES (7001,7001,'nav_menu','',0,9)")
    menu = [(230, 'custom', 'custom', 230, 0), (231, 'post_type', 'post', 223, 0), (232, 'post_type', 'post', 223, 231),
            (233, 'post_type', 'nav_menu_item', 230, 230), (234, 'post_type', 'post', 224, 0), (235, 'taxonomy', 'category', 1, 0),
            (236, 'custom', 'custom', 236, 0), (237, 'custom', 'custom', 237, 0), (238, 'custom', 'custom', 238, 0)]
    for pid, kind, obj, obj_id, parent in menu:
        for key, value in (('_menu_item_type', kind), ('_menu_item_menu_item_parent', str(parent)), ('_menu_item_object_id', str(obj_id)),
                           ('_menu_item_object', obj), ('_menu_item_target', ''), ('_menu_item_classes', '[""]'),
                           ('_menu_item_url', 'http://example.test/%d' % pid)):
            setup.append("INSERT INTO {prefix}postmeta (post_id,meta_key,meta_value) VALUES (%d,%s,%s)" % (B + pid, esc(key), esc(value)))
        setup.append("INSERT INTO {prefix}term_relationships (object_id,term_taxonomy_id,term_order) VALUES (%d,7001,0)" % (B + pid))
    setup.append("UPDATE {prefix}posts SET menu_order = id - %d WHERE ID BETWEEN %d AND %d" % (B + 229, B + 230, B + 238))
    comments = [(1, 200, '1'), (2, 200, '0'), (3, 200, 'spam'), (4, 201, '1'), (5, 201, 'trash'), (6, 202, 'post-trashed'),
                (7, 202, '1'), (8, 203, '0'), (9, 219, '1'), (10, 219, '0'), (11, 219, 'spam'), (12, 220, '1'), (13, 221, '1'), (14, 221, 'trash')]
    setup.append('INSERT INTO {prefix}comments (comment_ID,comment_post_ID,comment_author,comment_author_email,'
                 'comment_author_url,comment_author_IP,comment_date,comment_date_gmt,comment_content,comment_karma,'
                 'comment_approved,comment_agent,comment_type,comment_parent,user_id) VALUES ' + ','.join(
                     f"({B + cid},{B + pid},'a','','','','2022-01-01 00:00:00','2022-01-01 00:00:00','c',0,{esc(st)},'','comment',0,0)"
                     for cid, pid, st in comments))
    return setup, info


def write_calls(rng, info):
    """Each call has its own posts: `ids` are the posts whose rows are dumped afterwards."""
    by = lambda t, st: [i['id'] for i in info if i['type'] == t and i['status'] in st]
    simple = ('draft', 'pending', 'publish', 'private')
    posts = by('post', simple)
    pages = by('page', simple)
    rng.shuffle(posts)
    out = []

    def call(fn, *args, ids=(), filters=None, dump_result=False, counts=None):
        item = {'fn': fn, 'args': list(args), 'ids': [B + i if i < B else i for i in ids] or []}
        if filters:
            item['filters'] = filters
        if dump_result:
            item['dump_result'] = True
        if counts:
            item['counts'] = list(counts)
        out.append(item)

    for pid in posts[:8] + pages[:4]:
        call('wp_trash_post', B + pid, ids=[pid])
    call('wp_trash_post', B + posts[0], ids=[posts[0]])  # already trashed
    call('wp_trash_post', 999999, ids=[])
    for pid in posts[:4] + pages[:2]:
        call('wp_untrash_post', B + pid, ids=[pid])
    call('wp_untrash_post', B + posts[5], ids=[posts[5]])  # still trashed: restores
    call('wp_untrash_post', B + posts[9], ids=[posts[9]])  # not trashed
    for pid in posts[10:13]:
        call('wp_delete_post', B + pid, True, ids=[pid])
    for pid in posts[13:15] + pages[4:5]:
        call('wp_delete_post', B + pid, False, ids=[pid])
    call('wp_delete_post', B + posts[13], True, ids=[posts[13]])
    call('wp_delete_post', 999999, True, ids=[])
    for pid in by('book', ('publish', 'draft'))[:2]:
        call('wp_delete_post', B + pid, True, ids=[pid])
    others = [i for i in posts[15:] ]
    for pid in others[:6]:
        call('set_post_type', B + pid, rng.choice(['page', 'book', 'post', 'a b', '', 'ÜPPER']), ids=[pid])
    for pid in others[6:12]:
        call('add_ping', B + pid, rng.choice(['http://a.test/', ['http://b.test/', 'http://c.test/'], '']), ids=[pid])
    call('add_ping', 999999, 'http://x.test/', ids=[])
    call('add_ping', B + others[6], 'http://a.test/', ids=[others[6]])
    atts = by('attachment', ('inherit', 'private', 'trash'))
    for pid in atts[:8]:
        call('update_attached_file', B + pid, rng.choice(['2026/11/a.jpg', '/srv/uploads/2026/11/b.png', '/srv/uploads/', '', '0', 'x/y.gif']),
             '/srv/uploads', ids=[pid])
    call('update_attached_file', 999999, 'a.jpg', '/srv/uploads', ids=[])
    for pid in atts[8:14]:
        call('wp_update_attachment_metadata', B + pid,
             rng.choice([{'width': 10, 'height': 5}, {'file': 'a.jpg', 'sizes': {'thumbnail': {'file': 'a-150x150.jpg'}}}, [], '', 'x', None]), ids=[pid])
    call('wp_update_attachment_metadata', 999999, {'a': 1}, ids=[])
    call('wp_update_attachment_metadata', B + atts[8], {'width': 10, 'height': 5}, ids=[atts[8]])
    pic = B + 214
    seeds = [['lastpostmodified:server', 'timeinfo'], ['lastpostdate:gmt', 'timeinfo'], ['lastpostdate:blog:post', 'timeinfo'],
             ['posts-post', 'counts'], ['posts-post_readable', 'counts'], ['posts-page', 'counts'], ['other', 'timeinfo']]
    for flag in (0, 1, 0):
        call('set_option', 'default_pingback_flag', flag)
        for pid in (217, 218, 217, 999999):
            call('transition_op', '_publish_post_hook', 'publish', 'draft', B + pid if pid < B else pid, {}, ids=[pid])
            call('cron_events', 'do_pings')
    call('wp_set_post_tags', B + 217, 'alpha,beta', False, ids=[217])
    for new, old in (('publish', 'draft'), ('draft', 'publish'), ('publish', 'publish'), ('pending', 'draft'), ('trash', 'publish'), ('future', 'draft'), ('publish', 'future')):
        for pid in (217, 216, 218):
            p = B + pid
            call('transition_op', '_transition_post_status', new, old, p, {'seed': seeds}, ids=[pid], filters=SITE)
            call('transition_op', '_update_term_count_on_transition_post_status', new, old, p, {}, ids=[pid])
            call('cron_events', 'publish_future_post')
    counted = {'update_post_term_count_statuses': ['publish', 'draft']}
    for new, old in (('draft', 'pending'), ('publish', 'draft'), ('pending', 'publish'), ('draft', 'draft')):
        call('transition_op', '_update_term_count_on_transition_post_status', new, old, B + 217, {}, ids=[217], filters=counted)
    call('wp_set_post_tags', B + 217, 'gamma', True, ids=[217], filters=counted)
    for pid in (216, 217, 218):
        call('transition_op', '_transition_post_status', 'publish', 'private', B + pid, {}, ids=[pid], filters=dict(SITE, private_to_published=1))
        call('transition_op', '_future_post_hook', 'future', 'draft', B + pid if pid < B else pid, {}, ids=[pid], filters=SITE)
        call('cron_events', 'publish_future_post')
    for clear in (False, True, False, True, True, False):
        call('wp_schedule_update_user_counts', clear)
    call('wp_get_attachment_thumb_url', pic, ids=[214])
    call('update_attached_file', pic, '/srv/uploads/2026/11/pic.jpg', '/srv/uploads', ids=[214])
    call('wp_get_attachment_thumb_url', pic, ids=[214])
    call('wp_update_attachment_metadata', pic, {'width': 300, 'height': 200, 'file': '2026/11/pic.jpg', 'sizes': {
        'thumbnail': {'file': 'pic-150x150.jpg', 'width': 150, 'height': 150, 'mime-type': 'image/jpeg'}}}, ids=[214])
    call('wp_get_attachment_thumb_url', pic, ids=[214])
    call('wp_get_attachment_thumb_url', pic, ids=[214], filters={'wp_get_attachment_thumb_url': 'http://x.test/t.jpg'})
    call('wp_get_attachment_thumb_url', B + 215, ids=[215])
    call('wp_get_attachment_thumb_url', 999999, ids=[])
    call('wp_get_attachment_thumb_url', 0, ids=[])
    call('wp_get_attachment_thumb_url', B + 20, ids=[20])
    mimes = ['image/jpeg', 'image/png', 'audio/mpeg', 'video/mp4', 'application/pdf', 'text/plain', 'application/zip', 'application/x-gzip',
             'application/vnd.ms-excel', 'application/msword', 'application/octet-stream', 'text/html', 'application/javascript', 'image', 'audio',
             'foo', 'bar/baz', 'x-spreadsheet/y', '', '0', 'application/x-shockwave-flash', 'application/vnd.oasis.opendocument.text']
    for m in mimes + [B + 214, B + 215, B + 60, B + 61, B + 20, 999999, 0, '5', 7, 1.5, True]:
        # Other extensions list both formats and pick by directory read order, which Rust refuses.
        for ext in (None, '.svg', '.png', 'svg', 'PNG'):
            if ext is None:
                call('wp_mime_type_icon', m, filters=SITE)
            else:
                call('wp_mime_type_icon', m, ext, filters=SITE)
    for m in ('image/png', B + 214, 999999):
        call('wp_mime_type_icon', m, '.svg', filters=dict(SITE, wp_mime_type_icon='http://x.test/i.svg'))
    for pid in (B + 20, B + 1, pic, 999999, 0):
        call('get_page', pid)
    for url in ('http://site.test/?attachment_id=%d' % pic, 'http://site.test/?p=%d' % (B + 20), 'http://site.test/?p=%d' % pic,
                'http://other.test/?attachment_id=5', 'http://site.test/', 'http://site.test/about/', 'http://site.test/?page_id=%d' % (B + 1),
                'site.test', '', 'http://site.test/?attachment_id=', 'http://site.test/pic/', 'http://site.test/post-21/'):
        call('is_local_attachment', url, filters=SITE)
    for key in ('color', 'rating', 'nope', '', '0'):
        call('delete_post_meta_by_key', key, ids=posts[:10])
    tag_inputs = ['alpha,beta', ' alpha , gamma ,, ', '', [], ['one', 'two', 'two'], [5, 'seven'], ',,', 'a b', '0', ['0'], 'x' * 3,
                  'Tag with, comma', ["Q'uote", 'amp&amp'], None, [''], ['  ']]
    cat_inputs = [[1], ['1', '1', '2'], [], '', [''], ['News'], 'Uncategorized', [0], [999], '1,2', [1, 2, 3], None, ['5', 'x'], [3]]
    fresh = [i for i in posts[15:]]
    for n, pid in enumerate(fresh[:12]):
        call('wp_set_post_tags', B + pid, rng.choice(tag_inputs), rng.random() < .4, ids=[pid])
    for pid in fresh[12:16]:
        call('wp_add_post_tags', B + pid, rng.choice(tag_inputs), ids=[pid])
    for pid in fresh[16:26]:
        call('wp_set_post_terms', B + pid, rng.choice(tag_inputs), rng.choice(['post_tag', 'category']), rng.random() < .4, ids=[pid])
    for pid in fresh[:10]:
        call('wp_set_post_tags', B + pid, rng.choice(tag_inputs), rng.random() < .5, ids=[pid])  # again, over existing relationships
    for pid in fresh[:12]:
        for tax in ('post_tag', 'category', 'post_format', 'nope'):
            for args in ({}, {'fields': 'ids'}, {'fields': 'names'}, {'fields': 'slugs'}, {'fields': 'tt_ids'},
                         {'orderby': 'term_id', 'order': 'DESC'}, {'orderby': 'slug', 'fields': 'slugs'}, {'orderby': 'count', 'fields': 'ids', 'order': 'desc'}):
                call('wp_get_post_terms', B + pid, tax, args)
        call('wp_get_post_tags', B + pid)
        call('wp_get_post_tags', B + pid, {'fields': 'names'})
    call('wp_get_post_terms', 999999, 'post_tag')
    drafts = by('post', ('auto-draft',)) + by('post', ('draft',))
    for pid in fresh[26:] + drafts[:3]:
        call('wp_set_post_categories', B + pid, rng.choice(cat_inputs), rng.random() < .4, ids=[pid])
    for pid in pages[:2] + by('book', ('publish',))[:1]:
        call('wp_set_post_categories', B + pid, [], False, ids=[pid])
        call('wp_set_post_terms', B + pid, 'x', 'post_tag', False, ids=[pid])
    pubs = by('post', ('publish',))
    for pid in pubs[:14]:
        before = {'post_name': rng.choice(['old-a', 'old-b', 'brand-new', '', 'post-%d' % (pid + 1)]), 'post_date': '2021-02-0%d 10:00:00' % rng.randint(1, 9)}
        post = {'post_name': rng.choice(['old-a', 'old-b', 'post-%d' % pid, before['post_name']]), 'post_status': rng.choice(['publish', 'publish', 'draft']),
                'post_type': rng.choice(['post', 'post', 'page']), 'post_date': rng.choice(['2021-02-0%d 10:00:00' % rng.randint(1, 9), before['post_date']])}
        call('wp_check_for_changed_slugs', B + pid, post, before, ids=[pid])
        call('wp_check_for_changed_dates', B + pid, post, before, ids=[pid])
    for pid in by('attachment', ('inherit',))[:3]:
        post = {'post_name': 'img-new', 'post_status': 'inherit', 'post_type': 'attachment', 'post_date': '2021-03-03 00:00:00'}
        before = {'post_name': 'img-old', 'post_date': '2021-03-04 00:00:00'}
        call('wp_check_for_changed_slugs', B + pid, post, before, ids=[pid])
        call('wp_check_for_changed_dates', B + pid, post, before, ids=[pid])
    autos = [i['id'] for i in info if i['status'] == 'auto-draft']
    call('wp_delete_auto_drafts', ids=autos)
    call('wp_delete_auto_drafts', ids=autos)
    for pid in (200, 201, 202, 203, 200, 999999):
        call('wp_trash_post_comments', B + pid if pid < B else pid, ids=[pid] if pid < 999999 else [])
        call('wp_untrash_post_comments', B + pid if pid < B else pid, ids=[pid] if pid < 999999 else [])
        call('wp_trash_post_comments', B + pid if pid < B else pid, ids=[pid] if pid < 999999 else [])
    for pid in (200, 201, 202, 203):
        call('wp_untrash_post_comments', B + pid, ids=[pid])
    call('wp_trash_post', B + 900, ids=[900, 901])
    call('wp_untrash_post', B + 900, ids=[900, 901])
    call('wp_trash_post', B + 902, ids=[902, 903])
    call('wp_untrash_post', B + 902, ids=[902, 903], filters={'add_trashed_suffix_to_trashed_posts': False})
    # The trash/delete flows with comments and their short-circuit filters.
    call('wp_trash_post', B + 222, ids=[222], filters={'pre_trash_post': False})
    call('wp_delete_post', B + 222, True, ids=[222], filters={'pre_delete_post': False})
    call('wp_delete_post', B + 222, True, ids=[222], filters={'pre_delete_post': True})
    for pid in (219, 221):
        call('wp_trash_post', B + pid, ids=[pid])
        call('wp_untrash_post', B + pid, ids=[pid], filters={'pre_untrash_post': False})
        call('wp_untrash_post', B + pid, ids=[pid])
        call('wp_trash_post', B + pid, ids=[pid])
        call('wp_delete_post', B + pid, False, ids=[pid])
    call('wp_delete_post', B + 220, False, ids=[220])
    call('wp_delete_post', B + 220, True, ids=[220])
    for pid in (206, 207, 208, 208, 212, 213, 211):
        call('wp_add_trashed_suffix_to_post_name_for_post', B + pid, ids=[pid])
    for name, skip in (('dup-slug', 209), ('dup-slug', 0), ('none-slug', 0), ('dup-slug', 999999), ('post-%d' % (B + 1), 0)):
        call('wp_add_trashed_suffix_to_post_name_for_trashed_posts', name, B + skip if 0 < skip < B else skip, ids=[209, 210, 211, 212])
    for pt in ('post', 'page', 'attachment', 'revision', 'nav_menu_item', 'custom_css', 'wp_block', 'wp_template', 'wp_font_family', 'nope', '', 5, ['post']):
        call('use_block_editor_for_post_type', pt)
        call('use_block_editor_for_post_type', pt, filters={'use_block_editor_for_post_type': False})
        call('get_private_posts_cap_sql', pt)
    for pt in (['post', 'page'], ['post', 'nope'], ['nope'], [], 'wp_block', 'attachment'):
        call('get_private_posts_cap_sql', pt)
    for pt in ('post', ['post', 'page'], 'nope'):
        call('get_private_posts_cap_sql', pt, filters={'pub_priv_sql_capability': 'read'})
        call('get_private_posts_cap_sql', pt, filters={'pub_priv_sql_capability': ''})
    for pid in [B + 20, B + 1, B + 60, B + 85, 999999, 0]:
        call('use_block_editor_for_post', pid)
        call('is_post_embeddable', pid)
        call('use_block_editor_for_post', pid, filters={'use_block_editor_for_post': True})
        call('is_post_embeddable', pid, filters={'is_post_embeddable': True})
    call('wp_untrash_post_set_previous_status', 'draft', 5, 'publish')
    call('wp_untrash_post_set_previous_status', 'draft', 5, '')
    pg = B + 1
    for case in range(4):
        call('set_option', 'page_on_front', pg if case % 2 == 0 else 0)
        call('set_option', 'show_on_front', 'page')
        call('set_option', 'page_for_posts', pg if case in (1, 2) else B + 2)
        call('set_option', 'wp_page_for_privacy_policy', pg if case in (2, 3) else B + 4)
        call('set_option', 'sticky_posts', [pg, B + 20, pg] if case < 3 else [B + 20])
        call('reset_settings_and_read', pg, ids=[])
        call('reset_settings_and_read', B + 20, ids=[])
    loop_ids = [B + 14, B + 15, B + 4, B + 5, B + 9, B + 13, B + 2, B + 6]
    for parent, pid in ((0, B + 2), (B + 1, 0), (B + 2, B + 2), (B + 1, B + 2), (B + 6, B + 2), (B + 2, B + 6), (B + 14, B + 4), (B + 15, B + 5),
                        (B + 4, B + 14), (B + 13, B + 3), (999999, B + 4), (B + 9, B + 4), (B + 5, B + 9), (B + 1, B + 4), (B + 14, B + 15)):
        call('wp_check_post_hierarchy_for_loops', parent, pid, ids=[i - B for i in loop_ids])
    call('wp_set_post_tags', 0, 'x', ids=[])
    call('wp_set_post_categories', 999999, [], ids=[])
    for start in ([], [5, 7, '7', 9], 'notarray', [3, 3]):
        call('set_option', 'sticky_posts', start)
        for op, pid in (('stick', 5), ('stick', 8), ('stick', '8'), ('unstick', 7), ('unstick', 99), ('stick', 0), ('unstick', 5), ('unstick', 3), ('stick', 3)):
            call('sticky_op', op, pid)
    # Transition hooks: callbacks after the core ones run; earlier ones are refused.
    hooked = {'transition_post_status@25': 1, 'draft_to_publish': 1, 'publish_post@15': 1, 'publish_page@10': 1, 'post_updated@20': 1, 'wp_after_insert_post': 1}
    call('update_post_status', B + 904, 'publish', ids=[904], filters=dict(SITE, **hooked))
    call('update_post_status', B + 905, 'publish', ids=[905], filters=dict(SITE, **hooked))
    call('update_post_status', B + 904, 'draft', ids=[904], filters=dict(SITE, publish_to_draft=1, draft_post=1))
    # wp_insert_post() for a draft page, with the insert filters (new IDs follow the fixed posts).
    nid = 223
    for title, content, flt in (('Fresh page', 'Body', {}), ('Parented', 'Body', {'wp_insert_post_parent': B + 1}), ('', '', {}),
                                ('Blocked', 'x', {'wp_insert_post_empty_content': True}), ('Kept', 'y', {'wp_insert_post_empty_content': False}),
                                ('Loop', 'z', {'wp_insert_post_parent': B + 14})):
        call('insert_draft_page', 1, title, content, ids=[nid], filters=flt or None)
        if not flt.get('wp_insert_post_empty_content'):
            nid += 1
    nid = 228
    for title, content, excerpt, mime, guid, parent, file in (('Photo', 'Desc', 'Cap', 'image/jpeg', 'http://site.test/a.jpg', None, '2026/11/a.jpg'),
                                                              ('Photo', None, None, 'image/jpeg', 'http://site.test/b.jpg', B + 1, '2026/11/b.jpg'),
                                                              ('img-60', None, None, 'image/png', '', None, ''), ('', None, None, 'application/pdf', 'g', None, 'doc.pdf'),
                                                              ('Feed', None, None, 'text/plain', '', None, 'feed.txt'), ('Über Bild', None, None, 'image/gif', '', 0, 'u.gif')):
        call('insert_attachment', title, content, excerpt, mime, guid, parent, file, ids=[nid])
        nid += 1
    call('insert_attachment', 'Parented', None, None, 'image/png', 'http://site.test/p.png', None, 'p.png', filters={'wp_insert_post_parent': B + 4})
    call('insert_attachment', 'dup-slug', None, None, 'image/png', 'http://site.test/d.png', None, 'd.png')
    call('insert_attachment', 'Twin', None, None, 'image/png', 'http://site.test/t.png', None, 't.png', filters={'add_trashed_suffix_to_trashed_posts': False})
    page_args = [{}, {'child_of': B + 1}, {'child_of': B + 4}, {'parent': 0}, {'parent': B + 1}, {'parent': [B + 1, B + 4]}, {'hierarchical': 0},
                 {'sort_column': 'menu_order'}, {'sort_column': 'menu_order, post_title', 'sort_order': 'DESC'}, {'sort_column': 'post_modified_gmt, ID'},
                 {'exclude': [B + 2]}, {'exclude': '%d,%d' % (B + 2, B + 3), 'hierarchical': 0}, {'include': [B + 1, B + 5]}, {'include': '%d' % (B + 6), 'child_of': B + 1},
                 {'authors': '1'}, {'authors': 'wprs_admin,2'}, {'authors': 'nobody'}, {'number': 3}, {'number': 2, 'offset': 1, 'hierarchical': 0},
                 {'exclude_tree': B + 1}, {'exclude_tree': [B + 4, B + 14]}, {'post_status': 'publish,private'}, {'post_status': ['draft']},
                 {'post_status': 'bogus'}, {'post_type': 'post'}, {'post_type': 'nope'}, {'post_type': ['page']}, {'meta_key': 'color'},
                 'child_of=%d&sort_column=post_name' % (B + 1), {'sort_column': 'ID', 'hierarchical': 0}]
    for pt in ('post', 'page', 'attachment', 'book', 'nope', 'revision', 'nav_menu_item', ''):
        for perm in ('', 'readable'):
            call('wp_count_posts', pt, perm, False)
            call('wp_count_posts', pt, perm, True)
    call('wp_count_posts', 'post', '', False, filters={'wp_count_posts': {'publish': 1}})
    for args in page_args:
        call('get_pages', args)
    call('get_pages', {}, filters={'get_pages_query_args': {'post_type': 'page', 'posts_per_page': 1, 'orderby': 'ID'}})
    call('get_pages', {}, filters={'get_pages': []})
    slugs = ['post-21', 'post-22', 'POST-21', 'about', 'team', 'bio', 'img-60', 'img-61', 'book-85', 'feed', 'rss2', 'embed', 'atom', '123', '2', '13', '32',
             'page2', 'page', 'fresh', 'trash-page__trashed', '%c3%bcn%c3%af-c%c3%b6d%c3%a9', 'x' * 199, 'x' * 205, 'post-21-2', 'cmt-200', '']
    for slug in slugs:
        for pid, status, ptype, parent in ((0, 'publish', 'post', 0), (B + 21, 'publish', 'post', 0), (0, 'publish', 'page', 0), (0, 'publish', 'page', B + 1),
                                          (0, 'publish', 'page', B + 4), (0, 'inherit', 'attachment', 0), (B + 60, 'inherit', 'attachment', B + 1),
                                          (0, 'publish', 'book', 0), (0, 'draft', 'post', 0), (0, 'inherit', 'revision', 0), (0, 'publish', 'nav_menu_item', 0),
                                          (0, 'private', 'post', 0), (0, 'future', 'page', 0), (0, 'publish', 'user_request', 0)):
            call('wp_unique_post_slug', slug, pid, status, ptype, parent)
    for flt in ({'pre_wp_unique_post_slug': 'forced'}, {'wp_unique_post_slug': 'final'}, {'wp_unique_post_slug_is_bad_flat_slug': True},
                {'wp_unique_post_slug_is_bad_hierarchical_slug': True}, {'wp_unique_post_slug_is_bad_attachment_slug': True}):
        for slug, ptype in (('fresh', 'post'), ('fresh', 'page'), ('fresh', 'attachment'), ('post-21', 'post')):
            call('wp_unique_post_slug', slug, 0, 'publish' if ptype != 'attachment' else 'inherit', ptype, 0, filters=flt)
    # WP_Post magic accessors over posts with terms, parents and meta.
    call('wp_set_post_categories', B + 217, [1], False, ids=[217])
    for pid in [217, 1, 2, 4, 5, 6, 9, 14, 20, 21, 22, 30, 60, 61, 80, 85, 200, 214, 215, 999999, 0]:
        p = B + pid if 0 < pid < B else pid
        call('wp_post_to_array', p)
        for key in ('ancestors', 'page_template', 'post_category', 'tags_input', '_wp_page_template', 'color', 'extra', 'Mixed', 'mixed', 'EXTRA', 'nope', '', '0',
                    'post_title', 'rating', '_wp_attached_file'):
            call('wp_post_isset', p, key)
            if key in ('', '0') and pid == 214:
                continue  # raw values: PHP serializes arrays, Rust stores JSON
            call('wp_post_get', p, key)
    menu_ids = [230, 231, 232, 233, 234, 235, 236, 237, 238]
    call('wp_delete_post', B + 236, True, ids=menu_ids)
    call('wp_delete_post', B + 236, False, ids=menu_ids)
    call('wp_delete_post', B + 237, True, ids=menu_ids, filters={'pre_delete_post': False})
    call('wp_delete_post', B + 237, True, ids=menu_ids, filters={'pre_delete_post': True})
    call('wp_delete_post', B + 237, True, ids=menu_ids, filters={'before_delete_post': 1, 'delete_post': 1, 'deleted_post': 1, 'after_delete_post': 1})
    call('wp_delete_post', B + 238, True, ids=menu_ids, filters={'delete_post_nav_menu_item': 1, 'deleted_post_nav_menu_item': 1})
    call('wp_delete_post', B + 232, True, ids=menu_ids)
    call('wp_delete_post', B + 235, True, ids=menu_ids)
    call('wp_delete_post', B + 234, False, ids=menu_ids)
    call('wp_delete_post', B + 223, True, ids=[223] + menu_ids, filters={'delete_post_nav_menu_item': 1, 'deleted_post': 1})
    call('wp_delete_post', B + 230, True, ids=[223] + menu_ids)
    call('wp_delete_post', B + 224, True, ids=[224] + menu_ids)
    call('wp_delete_post', 999999 + 230, True, ids=[])
    call('wp_delete_post', B + 215, True, ids=[215], filters={'pre_delete_attachment': False})
    call('wp_delete_post', B + 215, True, ids=[215], filters={'delete_attachment': 1, 'delete_post': 1, 'deleted_post': 1})
    # WP_Rewrite::rewrite_rules with a permalink structure from pre_option_permalink_structure.
    one = {'^x/?$': 'index.php?x=1'}
    for structure in ('/%year%/%monthnum%/%postname%/', '/%postname%/', '/%post_id%', ''):
        pre = {'pre_option_permalink_structure': structure}
        call('rewrite_rules_op', filters=pre)
        for hook in ('post_rewrite_rules', 'date_rewrite_rules', 'root_rewrite_rules', 'comments_rewrite_rules', 'search_rewrite_rules',
                     'author_rewrite_rules', 'page_rewrite_rules', 'category_rewrite_rules', 'post_tag_rewrite_rules',
                     'post_format_rewrite_rules', 'rewrite_rules_array'):
            call('rewrite_rules_op', filters=dict(pre, **{hook: one}))
        call('rewrite_rules_op', filters=dict(pre, generate_rewrite_rules=1, post_rewrite_rules={}))
        call('rewrite_rules_op', filters=dict(pre, tag_rewrite_rules=one, deprecated_hook_trigger_error=False))
    # WP_Rewrite getters and rule generators under each permalink structure.
    methods = ['using_permalinks', 'using_index_permalinks', 'using_mod_rewrite_permalinks', 'get_date_permastruct', 'get_year_permastruct',
               'get_month_permastruct', 'get_day_permastruct', 'get_category_permastruct', 'get_tag_permastruct', 'get_author_permastruct',
               'get_search_permastruct', 'get_page_permastruct', 'get_feed_permastruct', 'get_comment_feed_permastruct']
    for structure in ('', '/%postname%/', '/%year%/%monthnum%/%day%/%postname%/', '/%day%/%monthnum%/%year%/%postname%/', '/%monthnum%/%day%/%year%/%postname%',
                      '/archives/%post_id%', '/index.php/%postname%/', 'index.php/%year%/%post_id%', '/blog/%category%/%postname%/', '/%author%/%postname%', '0',
                      '/%post_id%/%year%/%monthnum%', '/date/%year%/%monthnum%/%postname%'):
        pre = {'pre_option_permalink_structure': structure}
        for method in methods:
            call('rewrite_method', method, filters=pre)
        for name in ('category', 'post_tag', 'post_format', 'nope', 'post'):
            call('rewrite_method', 'get_extra_permastruct', name, filters=pre)
        if structure and structure != '0':
            for generated in ('/%postname%/', '%year%/%monthnum%/%postname%', '/blog/%category%/%postname%/', 'plain/%pagename%', '%author%'):
                for walk in (False, True):
                    call('rewrite_method', 'generate_rewrite_rule', generated, walk, filters=pre)
            call('rewrite_method', 'page_rewrite_rules', filters=pre)
        for base in ({'pre_option_category_base': 'topics', 'pre_option_tag_base': 'labels'}, {'pre_option_category_base': '0'}):
            call('rewrite_method', 'get_category_permastruct', filters=dict(pre, **base))
            call('rewrite_method', 'get_tag_permastruct', filters=dict(pre, **base))
    # wp_insert_post / wp_update_post with a postarr: each new row is dumped through its returned ID.
    for postarr in ({'post_title': 'Generic one', 'post_content': 'Body one', 'post_status': 'draft'},
                    {'post_title': 'Generic pub', 'post_content': 'Body pub', 'post_status': 'publish'},
                    {'post_title': 'Generic priv', 'post_content': 'Body priv', 'post_status': 'private'},
                    {'post_title': 'Generic pend', 'post_content': 'Body pend', 'post_status': 'pending'},
                    {'post_title': 'Generic page', 'post_content': 'Page body', 'post_status': 'publish', 'post_type': 'page'},
                    {'post_title': 'Generic dated', 'post_content': 'D', 'post_status': 'publish', 'post_date': '2020-05-06 07:08:09'},
                    {'post_title': 'Generic future', 'post_content': 'F', 'post_status': 'publish', 'post_date': '2090-05-06 07:08:09'},
                    {'post_title': 'Generic slug', 'post_content': 'S', 'post_status': 'publish', 'post_name': 'my-fixed-slug'},
                    {'post_title': 'Generic excerpt', 'post_content': 'E', 'post_excerpt': 'Short', 'post_status': 'publish', 'menu_order': 4},
                    {'post_title': '', 'post_content': '', 'post_status': 'draft'},
                    {'post_title': 'Generic pass', 'post_content': 'P', 'post_status': 'publish', 'post_password': 'secret'},
                    {'post_title': 'Generic closed', 'post_content': 'C', 'post_status': 'publish', 'comment_status': 'closed', 'ping_status': 'closed'}):
        call('wp_insert_post', postarr, dump_result=True)
    for postarr in ({'post_title': 'Dup slug A', 'post_status': 'publish', 'post_name': 'my-fixed-slug', 'post_content': 'x'},
                    {'post_title': 'Dup slug A', 'post_status': 'publish', 'post_name': 'my-fixed-slug', 'post_content': 'x'},
                    {'post_title': 'Dup page', 'post_status': 'publish', 'post_name': 'my-fixed-slug', 'post_type': 'page'},
                    {'post_title': 'Upper Slug', 'post_status': 'publish', 'post_name': 'Upper Case Slug', 'post_content': 'x'},
                    {'post_title': 'Unicode \u4f60\u597d t\u00eate', 'post_status': 'publish', 'post_content': 'x'},
                    {'post_title': 'Child page', 'post_status': 'publish', 'post_type': 'page', 'post_parent': B + 203, 'menu_order': 3},
                    {'post_title': 'Orphan parent', 'post_status': 'publish', 'post_type': 'page', 'post_parent': 999999},
                    {'post_title': 'Trash me', 'post_status': 'trash', 'post_content': 'x'},
                    {'post_title': 'Auto', 'post_status': 'auto-draft', 'post_content': 'x'},
                    {'post_title': 'Weird status', 'post_status': 'nope', 'post_content': 'x'},
                    {'post_title': 'Gmt only', 'post_status': 'publish', 'post_date_gmt': '2021-02-03 04:05:06', 'post_content': 'x'},
                    {'post_title': 'Zero date', 'post_status': 'publish', 'post_date': '0000-00-00 00:00:00', 'post_content': 'x'},
                    {'post_title': 'Bad date', 'post_status': 'publish', 'post_date': 'garbage', 'post_content': 'x'},
                    {'post_title': 'Other author', 'post_status': 'publish', 'post_author': 2, 'post_content': 'x'},
                    {'post_title': 'Missing author', 'post_status': 'publish', 'post_author': 987654, 'post_content': 'x'},
                    {'post_title': '<b>Tagged</b> & "quoted" title', 'post_status': 'publish', 'post_content': '<p>para</p><script>x()</script>'},
                    {'post_title': 'Filtered', 'post_status': 'publish', 'post_content': 'x', 'post_content_filtered': 'cached'},
                    {'post_title': 'Long ' + 'word ' * 80, 'post_status': 'publish', 'post_content': 'x'},
                    {'post_title': 'Numeric parent post', 'post_status': 'publish', 'post_parent': B + 222, 'post_content': 'x'}):
        call('wp_insert_post', postarr, dump_result=True)
    for postarr in ({'ID': B + 208, 'post_title': 'Renamed plain'},
                    {'ID': B + 208, 'post_status': 'draft'},
                    {'ID': B + 208, 'post_status': 'publish'},
                    {'ID': B + 202, 'post_content': 'New content', 'post_excerpt': 'ex'},
                    {'ID': B + 202, 'post_name': 'renamed-slug', 'post_status': 'publish'},
                    {'ID': B + 202, 'post_name': 'plain'},
                    {'ID': B + 225, 'post_status': 'private'},
                    {'ID': B + 225, 'post_status': 'trash'},
                    {'ID': B + 225, 'post_status': 'publish'},
                    {'ID': B + 208, 'post_status': 'trash'},
                    {'ID': B + 208, 'post_status': 'draft'},
                    {'ID': B + 904, 'post_status': 'publish'},
                    {'ID': B + 904, 'post_date': '2091-01-02 03:04:05', 'post_status': 'publish'},
                    {'ID': B + 905, 'post_title': 'Soon renamed', 'post_parent': B + 203},
                    {'ID': B + 216, 'post_status': 'publish'},
                    {'ID': 999999, 'post_title': 'nope'},
                    {'ID': B + 203, 'post_author': 2, 'menu_order': 9, 'comment_status': 'closed', 'ping_status': 'closed', 'post_password': 'pw'}):
        call('wp_update_post', postarr, dump_result=True)
    # The post meta API (add/update/delete_post_meta) with its short-circuit filters and revision redirect.
    pm = B + 208
    for key, value, unique in (('m1', 'a', False), ('m1', 'b', False), ('m1', 'c', True), ('m2', ['x', 'y'], False), ('m3', 5, False),
                               ('m3', '5', True), ('_m4', {'k': 'v'}, False), ('', 'x', False), ('m5', '', False), ('m1', 'a', False)):
        call('add_post_meta', pm, key, value, unique, ids=[208])
    for key, value in (('m1', 'z'), ('m6', 'new'), ('m6', 'new'), ('m3', 6), ('m2', ['q']), ('m2', ['q']), ('', 'x'), ('m7', '')):
        call('update_post_meta', pm, key, value, ids=[208])
    for key, value in (('m1', 'a'), ('m1', 'nope'), ('m6', ''), ('m6', ''), ('missing', ''), ('m3', 6)):
        call('delete_post_meta', pm, key, value, ids=[208])
    call('add_post_meta', 0, 'm1', 'x')
    call('update_post_meta', 999999, 'm1', 'x', ids=[])
    call('delete_post_meta', 999999, 'm1', '')
    for hook, value in (('add_post_metadata', False), ('add_post_metadata', 77), ('add_post_metadata', None)):
        call('add_post_meta', pm, 'f1', 'v', ids=[208], filters={hook: value})
    for value in (False, True, None):
        call('update_post_meta', pm, 'f1', 'w', ids=[208], filters={'update_post_metadata': value})
        call('delete_post_meta', pm, 'f1', '', ids=[208], filters={'delete_post_metadata': value})
    call('update_post_meta', pm, 'f2', 'filtered', ids=[208], filters={'sanitize_post_meta_f2': 'sanitized'})
    call('add_post_meta', pm, 'f3', 'filtered', ids=[208], filters={'sanitize_post_meta_f3_for_post': 'specific'})
    # Hook firings of wp_insert_post / wp_update_post, counted on both sides.
    post_hooks = ['pre_post_insert', 'pre_post_update', 'save_post', 'save_post_post', 'wp_insert_post', 'post_updated', 'edit_post', 'edit_post_post',
                  'transition_post_status', 'draft_to_publish', 'new_to_draft', 'publish_post', 'wp_after_insert_post', 'private_to_published']
    post_hooks = [h + '@99' for h in post_hooks]
    call('wp_insert_post', {'post_title': 'Counted draft', 'post_status': 'draft', 'post_content': 'x'}, dump_result=True, counts=post_hooks)
    call('wp_insert_post', {'post_title': 'Counted publish', 'post_status': 'publish', 'post_content': 'x'}, dump_result=True, counts=post_hooks)
    call('wp_update_post', {'ID': B + 208, 'post_status': 'private'}, dump_result=True, counts=post_hooks)
    call('wp_update_post', {'ID': B + 208, 'post_status': 'publish'}, dump_result=True, counts=post_hooks)
    call('wp_update_post', {'ID': B + 208, 'post_title': 'Counted rename'}, dump_result=True, counts=post_hooks)
    call('wp_update_post', {'ID': B + 202, 'post_status': 'publish'}, dump_result=True, counts=post_hooks)
    # Attachment insert/update hooks: wp_insert_attachment_data, add_attachment, edit_attachment, attachment_updated.
    att_hooks = ['wp_insert_attachment_data@99', 'add_attachment@99', 'edit_attachment@99', 'attachment_updated@99']
    call('wp_insert_attachment', {'post_title': 'New Att', 'post_mime_type': 'image/png', 'guid': 'http://site.test/new-att.png'}, '2026/11/new-att.png', 0, dump_result=True, counts=att_hooks)
    call('wp_insert_attachment', {'ID': B + 214, 'post_title': 'Updated Att', 'post_mime_type': 'image/jpeg'}, False, 0, dump_result=True, counts=att_hooks)
    # Non-column entries: categories, tags, taxonomies, meta, import ID, GUID, trackbacks.
    for postarr in ({'post_title': 'Cat one', 'post_status': 'publish', 'post_category': [1], 'post_content': 'x'},
                    {'post_title': 'Cat none', 'post_status': 'publish', 'post_category': [0], 'post_content': 'x'},
                    {'post_title': 'Cat empty', 'post_status': 'publish', 'post_category': [], 'post_content': 'x'},
                    {'post_title': 'Cat page', 'post_status': 'publish', 'post_type': 'page', 'post_category': [1], 'post_content': 'x'},
                    {'post_title': 'Tags', 'post_status': 'publish', 'tags_input': 'alpha, beta', 'post_content': 'x'},
                    {'post_title': 'Tags array', 'post_status': 'publish', 'tags_input': ['gamma', 'delta'], 'post_content': 'x'},
                    {'post_title': 'Tax input', 'post_status': 'publish', 'tax_input': {'post_tag': ['epsilon', 'zeta'], 'category': [1]}, 'post_content': 'x'},
                    {'post_title': 'Tax unknown', 'post_status': 'publish', 'tax_input': {'nope': ['a']}, 'post_content': 'x'},
                    {'post_title': 'Meta', 'post_status': 'publish', 'meta_input': {'k1': 'v1', 'k2': 'v2', '_hidden': 'h'}, 'post_content': 'x'},
                    {'post_title': 'Meta array', 'post_status': 'publish', 'meta_input': {'arr': ['a', 'b'], 'num': 5}, 'post_content': 'x'},
                    {'post_title': 'Import', 'post_status': 'publish', 'import_id': B + 7000, 'post_content': 'x'},
                    {'post_title': 'Import taken', 'post_status': 'publish', 'import_id': B + 208, 'post_content': 'x'},
                    {'post_title': 'Guid', 'post_status': 'publish', 'guid': 'http://example.test/custom-guid', 'post_content': 'x'},
                    {'post_title': 'Ping', 'post_status': 'publish', 'to_ping': 'http://a.test/tb  \n http://b.test/tb', 'pinged': 'http://c.test/tb', 'post_content': 'x'},
                    {'post_title': 'Mime', 'post_status': 'publish', 'post_mime_type': 'text/x-test', 'post_content': 'x'},
                    {'post_title': 'Tpl page', 'post_status': 'publish', 'post_type': 'page', 'page_template': 'default', 'post_content': 'x'}):
        call('wp_insert_post', postarr, dump_result=True)
    # User/post counts and the author SQL they share.
    for strategy in ('time', 'memory', '', 'other'):
        for site in (None, 0, 1, 2):
            call('count_users', strategy, site)
    call('count_users', 'time', None, filters={'pre_count_users': {'total_users': 7, 'avail_roles': {}}})
    call('count_users', 'time', None, filters={'pre_count_users': False})
    call('count_users', 'memory', None, filters={'pre_count_users': 5})
    for users in ([1], [1, 2, 3], [2, 2, 1], [0], [], [999999], ['3', 'x', 4], [U + 1, 1]):
        for ptype in ('post', 'page', ['post', 'page'], ['page', 'post', 'post'], 'nope', ['post', 'nope'], 'attachment'):
            for public_only in (False, True):
                call('count_many_users_posts', users, ptype, public_only)
    call('count_many_users_posts', [1, 2], 'post', False, filters={'pre_count_many_users_posts': [1]})
    call('count_many_users_posts', [1, 2], 'post', False, filters={'pre_count_many_users_posts': False})
    call('count_many_users_posts', [1, 2], 'post', False, filters={'pub_priv_sql_capability': 'read'})
    call('count_many_users_posts', 5, 'post')
    call('count_many_users_posts', None)
    for uid in (1, 2, 3, 0, 999999, '2'):
        for ptype in ('post', 'page', ['post', 'page'], 'nope', 'attachment'):
            for public_only in (False, True):
                call('count_user_posts', uid, ptype, public_only)
    call('count_user_posts', 1, 'post', False, filters={'get_usernumposts': 99})
    call('count_user_posts', 1, 'post', False, filters={'pub_priv_sql_capability': 'read'})
    for ptype in ('post', ['post', 'page'], 'nope', [], ['nope']):
        for full in (True, False):
            for author in (None, 1, 2, 0):
                for public_only in (False, True):
                    call('get_posts_by_author_sql', ptype, full, author, public_only)
    # WP_Post::filter in every context, on posts with markup and quotes.
    call('wp_update_post', {'ID': B + 208, 'post_title': 'Fil <b>ter</b> "q" & \'s\'', 'post_content': '<p class="x">Para &amp; text</p>\nline2 [gallery]', 'post_excerpt': 'Exc <i>erpt</i> & more', 'post_password': 'pw"1'}, ids=[208])
    for pid in (208, 203, 214, 216, 999999, 0):
        for context in ('raw', 'edit', 'display', 'attribute', 'js', 'db', 'nope', '', 'rss', 'edit'):
            call('wp_post_filter', B + pid if 0 < pid < B else pid, context)
    call('wp_post_filter', B + 208, 'edit', filters={'user_can_richedit': False})
    call('wp_post_filter', B + 208, 'display', filters={'the_title': 'T'})
    call('wp_post_filter', B + 208, 'display', filters={'post_title': 'Filtered title'})
    # trackback_url_list: unsafe URLs fail in wp_safe_remote_post, leaving the post untouched.
    for tb, pid in (('', 208), ('0', 208), ('http://127.0.0.1:1/tb', 208), ('http://127.0.0.1:1/a, http://localhost:1/b ', 208), (',', 208),
                    ('http://127.0.0.1:1/tb', 999999), ('http://127.0.0.1:1/tb', 203), ('not a url', 208)):
        call('trackback_url_list', tb, B + pid if 0 < pid < B else pid, ids=[208, 203])
    for postarr in ({'ID': B + 202, 'post_category': [1], 'meta_input': {'upd': 'one'}, 'tags_input': 'omega'},
                    {'ID': B + 202, 'meta_input': {'upd': 'two'}},
                    {'ID': B + 202, 'tax_input': {'post_tag': ['sigma']}}):
        call('wp_update_post', postarr, dump_result=True)
    # Hook parity: post_updated, icon_dir/icon_dir_uri/icon_dirs, wp_get_original_image_path,
    # pre_delete_attachment and delete_attachment.
    call('wp_update_post', {'ID': B + 202, 'post_title': 'Post updated hook'}, dump_result=True, counts=['post_updated@15'])
    # post-formats.php: slugs, strings, has_post_format, get_post_format_link, _post_format_link/get_term/get_terms/wp_get_object_terms
    call('get_post_format_slugs')
    for slug in ('', False, 'standard', 'aside', 'video', 'quote', 'unknown'):
        call('get_post_format_string', slug)
    call('has_post_format', [], B + 208)
    call('has_post_format', 'aside', B + 208)
    call('set_post_format', B + 208, 'aside', ids=[208])
    for fmt in ([], 'aside', ['quote', 'aside'], 'video', 'standard'):
        call('has_post_format', fmt, B + 208)
    call('has_post_format', 'aside', 999999)
    for fmt in ('aside', 'video', 'nope'):
        call('get_post_format_link', fmt)
    call('_post_format_link', 'http://site.test/?post_format=post-format-aside&foo=1', {'slug': 'post-format-aside'}, 'post_format')
    call('_post_format_link', 'http://site.test/?cat=1', {'slug': 'post-format-aside'}, 'category')
    call('_post_format_get_term', {'slug': 'post-format-aside', 'name': 'post-format-aside'})
    call('_post_format_get_term', {'slug': 'post-format-unknown', 'name': 'x'})
    call('_post_format_get_term', {'name': 'no-slug'})
    call('_post_format_get_terms', ['post-format-aside', 'post-format-video'], ['post_format'], {'fields': 'names'})
    call('_post_format_get_terms', [{'taxonomy': 'post_format', 'slug': 'post-format-quote', 'name': 'raw'}, {'taxonomy': 'category', 'slug': 'news', 'name': 'News'}], ['post_format', 'category'], {})
    call('_post_format_get_terms', [{'taxonomy': 'post_format', 'slug': 'post-format-quote', 'name': 'raw'}], ['category'], {})
    call('_post_format_wp_get_object_terms', [{'taxonomy': 'post_format', 'slug': 'post-format-audio', 'name': 'raw'}, {'taxonomy': 'category', 'slug': 'news', 'name': 'News'}])
    # revision.php: wp_is_post_revision, _wp_get_post_revision_version, wp_get_post_revisions_url,
    # _wp_copy_post_meta, wp_save_revisioned_meta_fields, wp_restore_post_revision_meta,
    # wp_restore_post_revision + hook, wp_check_revisioned_meta_fields_have_changed,
    # _wp_upgrade_revisions_of_post, _wp_preview_post_thumbnail_filter, _wp_preview_meta_filter,
    # _wp_preview_terms_filter, _set_preview
    for pid in (B + 80, B + 20, 999999, 0):
        call('wp_is_post_revision', pid)
    for rev in ({'post_name': '20-revision-v1'}, {'post_name': '20-autosave-v3'}, {'post_name': '20-revision-1'}, {'post_name': 'plain'}, 'not-array'):
        call('_wp_get_post_revision_version', rev)
    for pid in (B + 20, B + 80, B + 60, 999999):
        call('wp_get_post_revisions_url', pid)
    rev_meta_f = {'wp_post_revision_meta_keys': ['rev_note']}
    call('add_post_meta', B + 208, 'rev_note', 'note1', False, ids=[208])
    call('_wp_copy_post_meta', B + 208, B + 80, 'rev_note', ids=[80])
    call('wp_check_revisioned_meta_fields_have_changed', False, B + 80, B + 208, filters=rev_meta_f)
    call('update_post_meta', B + 208, 'rev_note', 'note2', '', ids=[208])
    call('wp_check_revisioned_meta_fields_have_changed', False, B + 80, B + 208, filters=rev_meta_f)
    call('wp_save_revisioned_meta_fields', B + 81, B + 208, ids=[81], filters=rev_meta_f)
    call('wp_restore_post_revision_meta', B + 208, B + 80, ids=[208], filters=rev_meta_f)
    call('wp_restore_post_revision', B + 80, None, ids=[20, 80], counts=['wp_restore_post_revision@99'])
    call('wp_restore_post_revision', B + 80, ['nonexistent'], ids=[20])
    call('wp_restore_post_revision', B + 20, None)
    call('_wp_upgrade_revisions_of_post', B + 20, [B + 80, B + 81], ids=[20, 80, 81])
    call('_wp_preview_post_thumbnail_filter', None, B + 208, '_thumbnail_id', B + 208, '42', str(B + 208))
    call('_wp_preview_post_thumbnail_filter', None, B + 208, '_thumbnail_id', B + 208, '-1', str(B + 208))
    call('_wp_preview_post_thumbnail_filter', 'orig', B + 208, 'other_key', B + 208, '42', str(B + 208))
    call('_wp_preview_post_thumbnail_filter', 'orig', B + 208, '_thumbnail_id', B + 20, '42', str(B + 208))
    call('_wp_preview_meta_filter', 'orig', B + 208, 'other_key', True, B + 208)
    call('_wp_preview_meta_filter', 'orig', B + 208, 'rev_note', True, B + 208, filters=rev_meta_f)
    call('_wp_preview_terms_filter', ['orig'], B + 208, 'post_format', B + 208, 'standard')
    call('_wp_preview_terms_filter', ['orig'], B + 208, 'post_format', B + 208, 'aside')
    call('_wp_preview_terms_filter', ['orig'], B + 208, 'category', B + 208, 'aside')
    call('_set_preview', B + 208)
    call('_set_preview', 999999)
    call('revision_extra_op', 'prune', B + 20, 1, ids=[20, 80, 81], counts=['wp_save_post_revision_revisions_before_deletion@99'])
    call('wp_mime_type_icon', 'image/png', '.svg', filters=dict(SITE, icon_dir_uri='http://cdn.test/icons'))
    call('wp_mime_type_icon', 'image/png', '.svg', filters=dict(SITE, icon_dir='/var/empty'))
    call('wp_mime_type_icon', 'image/png', '.svg', filters=dict(SITE, icon_dirs=[]))
    call('wp_get_original_image_path', pic, False, '/srv/uploads')
    call('wp_get_original_image_path', pic, True, '/srv/uploads')
    call('wp_get_original_image_path', pic, False, '/srv/uploads', filters={'wp_get_original_image_path': '/custom/orig.jpg'})
    call('wp_update_attachment_metadata', pic, {'width': 300, 'height': 200, 'file': '2026/11/pic.jpg', 'original_image': 'pic-orig.jpg'}, ids=[214])
    call('wp_get_original_image_path', pic, False, '/srv/uploads')
    call('wp_get_original_image_path', B + 20, False, '/srv/uploads')
    call('wp_get_original_image_path', 999999, False, '/srv/uploads')
    if atts:
        att_del = atts[-1]
        call('wp_delete_attachment', B + att_del, True, ids=[att_del], filters={'pre_delete_attachment': False})
        call('wp_delete_attachment', B + att_del, True, ids=[att_del], counts=['delete_attachment'])
    call('wp_delete_attachment', B + 20, True, ids=[20])
    call('wp_delete_attachment', 999999, True, ids=[])
    return out


QUERIES = [
    {}, {'p': 1}, {'p': 2}, {'p': 9999}, {'page_id': 2}, {'page_id': 12}, {'pagename': 'sample-page'}, {'pagename': 'wprs-page'},
    {'pagename': 'privacy-policy'}, {'pagename': 'nope'}, {'name': 'hello-world'}, {'name': 'nope'}, {'attachment_id': 28},
    {'attachment': 'wprs-cap-att-unattached'}, {'cat': 1}, {'cat': 2}, {'cat': 999}, {'category_name': 'wprs-category'},
    {'category_name': 'nope'}, {'tag': 'wprs-tag'}, {'tag_id': 3}, {'tag': 'nope'}, {'author': 1}, {'author': 4},
    {'author_name': 'wprs_admin'}, {'author': 99999}, {'s': 'hello'}, {'s': ''}, {'year': 2020}, {'m': '202011'},
    {'year': 2024, 'monthnum': 3, 'day': 5}, {'hour': 5}, {'hour': 5, 'minute': 3}, {'feed': 'rss2'}, {'feed': 'feed'},
    {'feed': 'atom', 'p': 1}, {'feed': 'comments-rss2', 'withcomments': 1}, {'post_type': 'page'}, {'post_type': ['post', 'page']},
    {'post_type': 'attachment'}, {'paged': 2}, {'taxonomy': 'category', 'term': 'uncategorized'},
    {'taxonomy': 'post_tag', 'term': 'wprs-tag'}, {'post_format': 'post-format-aside'}, {'embed': 'true', 'p': 1},
    {'robots': 1}, {'favicon': 1}, {'sitemap': 'posts'}, {'error': 404}, {'trackback': 1, 'p': 1},
    {'preview': 'true', 'p': 1}, {'post_type': 'post', 'name': 'hello-world'}, {'post_type': 'page', 'name': 'sample-page'},
    {'cat': 1, 'tag': 'wprs-tag'}, {'category_name': 'wprs-category', 'author': 1}, {'static': 'true'},
    {'p': 1, 'cpage': 2}, {'page': 2, 'name': 'hello-world'}, {'post_type': 'nope'},
]
TAG_ARGS = {
    'is_single': ['', 1, '1', 'hello-world', 'Hello world!', [1, 5], 'nope', 'a/b', '/x', 0, '0', [2, 'hello-world'], 'hello-world/x'],
    'is_page': ['', 2, '2', 'sample-page', 'Sample Page', [2, 12], 'sample-page/x', 'parent/child', 'wprs-page', 12, '/sample-page', 0],
    'is_attachment': ['', 28, '28', 'wprs-cap-att-unattached', 'Capability att-unattached', [28, 29], 'nope'],
    'is_author': ['', 1, '1', 'wprs_admin', ['wprs_admin'], 'nope', [4, 1], 0],
    'is_category': ['', 1, '1', 'Uncategorized', 'uncategorized', [2, 'wprs-category'], 'Harness category', 'nope', 0],
    'is_tag': ['', 3, '3', 'wprs-tag', 'Harness tag', ['x', 3], 'nope'],
    'is_tax': [['', ''], ['category', ''], ['post_tag', ''], [['category', 'post_tag'], ''], ['category', 1], ['category', 'uncategorized'],
               ['post_tag', 'wprs-tag'], ['post_format', 'post-format-aside'], ['nope', ''], ['category', ['x', 'wprs-category']],
               ['wprs_unregistered_tax', ''], [['category'], 0], ['post_format', 4]],
    'is_post_type_archive': ['', 'post', 'page', ['post', 'page'], 'nope', 'attachment'],
    'is_singular': ['', 'post', 'page', ['post', 'page'], 'attachment', 'nope', 0],
    'is_feed': ['', 'rss2', 'atom', ['rss2', 'atom'], 'feed', 'rdf', 'comments-rss2'],
}
ZERO = ['is_archive', 'is_date', 'is_day', 'is_embed', 'is_favicon', 'is_home', 'is_month', 'is_paged', 'is_preview',
        'is_privacy_policy', 'is_robots', 'is_search', 'is_sitemap', 'is_time', 'is_trackback', 'is_year', 'is_404',
        'is_comment_feed', 'is_main_query', 'get_queried_object_id', 'get_queried_object']


def query_cases(rng):
    out = []
    for vars_ in QUERIES:
        calls = [{'fn': fn, 'args': []} for fn in ZERO]
        for fn, argsets in TAG_ARGS.items():
            for a in argsets:
                calls.append({'fn': fn, 'args': a if isinstance(a, list) and fn == 'is_tax' else [a]})
        for var in ('p', 'name', 'cat', 'nope', 'posts_per_page', 'post_type', 'paged', 'feed', 'author', 's'):
            calls.append({'fn': 'get_query_var', 'args': [var]})
        calls.append({'fn': 'get_query_var', 'args': ['nope', 'fallback']})
        calls.append({'fn': 'set_query_var', 'args': ['nope', 'now-set']})
        calls.append({'fn': 'get_query_var', 'args': ['nope', 'fallback']})
        calls.append({'fn': 'get_query_var', 'args': [5, 'x']})
        # A search puts a random per-process placeholder into the vars; its hash cannot match.
        hashable = 's' not in vars_
        if hashable:
            calls.append({'fn': 'query_vars_serialized', 'args': []})
        for name in ('query_vars_hash', 'query_vars_changed', 'nope', ''):
            if hashable or name != 'query_vars_hash':
                calls += [{'fn': '__get', 'args': [name]}, {'fn': '__isset', 'args': [name]}]
        calls += [{'fn': 'parse_query_vars', 'args': []}, {'fn': '__get', 'args': ['query_vars_changed']},
                  *([{'fn': '__get', 'args': ['query_vars_hash']}] if hashable else []),
                  {'fn': 'is_comments_popup', 'args': []}, {'fn': 'lazyload_term_meta', 'args': ['chk']}, {'fn': 'lazyload_comment_meta', 'args': [None]},
                  {'fn': '__call', 'args': ['nope']}, {'fn': '__call', 'args': ['init_query_flags']}, {'fn': 'is_home', 'args': []},
                  {'fn': 'is_single', 'args': []}, {'fn': 'is_404', 'args': []}, {'fn': 'is_embed', 'args': []}, {'fn': 'is_singular', 'args': []},
                  {'fn': 'is_main_query', 'args': []}]
        out.append({'vars': vars_, 'main': True, 'calls': calls})
    out.append({'vars': {'p': 1}, 'main': False, 'calls': [{'fn': 'is_main_query', 'args': []}, {'fn': 'is_single', 'args': []}]})
    out.append({'vars': {'s': 'img', 'post_type': 'attachment', 'post_status': 'inherit'}, 'main': False, 'filters': {'wp_allow_query_attachment_by_filename': True},
                'calls': [{'fn': 'query_request', 'args': []}, {'fn': 'query_post_ids', 'args': []}]})
    for flt in ({'post_search_columns': ['post_title']}, {'post_search_columns': ['post_excerpt', 'nope']}, {'post_search_columns': []}, {'post_search_columns': 'post_content'}):
        out.append({'vars': {'s': 'alpha', 'post_type': 'post'}, 'main': False, 'filters': flt, 'calls': [{'fn': 'query_post_ids', 'args': []}, {'fn': 'query_found_posts', 'args': []}]})
    feed_calls = [{'fn': 'have_comments', 'args': []}, {'fn': 'the_comment', 'args': []}, {'fn': 'have_comments', 'args': []}, {'fn': 'the_comment', 'args': []}]
    for flt in ({'comment_feed_limits': 'LIMIT 1'}, {'comment_feed_orderby': 'comment_ID ASC'}, {'comment_feed_where': "WHERE comment_approved = '1'"},
                {'comment_feed_join': ''}, {'comment_feed_groupby': 'comment_ID'}):
        for vars_ in ({'feed': 'comments-rss2'}, {'p': 1, 'feed': 'comments-rss2'}):
            if ('comment_feed_where' in flt or 'comment_feed_join' in flt) and 'p' not in vars_:
                continue  # a replaced WHERE without the post join's table names fails on both sides
            out.append({'vars': vars_, 'main': True, 'snapshot': True, 'filters': flt, 'calls': feed_calls})
    clause_calls = [{'fn': 'query_request', 'args': []}, {'fn': 'query_post_ids', 'args': []}, {'fn': 'query_found_posts', 'args': []}]
    base = {'post_type': 'post', 'posts_per_page': 3, 'orderby': 'ID', 'order': 'ASC'}
    for flt in ({'posts_where': ' AND wp_posts.ID > 100025'}, {'posts_join': ''}, {'posts_where_paged': " AND wp_posts.post_status = 'publish'"},
                {'posts_groupby': 'wp_posts.ID'}, {'posts_join_paged': ''}, {'posts_orderby': 'wp_posts.ID DESC'}, {'posts_distinct': 'DISTINCT'},
                {'post_limits': 'LIMIT 2'}, {'posts_fields': 'wp_posts.*'}, {'posts_where_request': ' AND wp_posts.ID < 100030'},
                {'posts_groupby_request': ''}, {'posts_join_request': ''}, {'posts_orderby_request': 'wp_posts.post_title ASC'},
                {'posts_distinct_request': ''}, {'posts_fields_request': 'wp_posts.*'}, {'post_limits_request': 'LIMIT 0, 1'},
                {'posts_clauses': {'where': " AND wp_posts.post_type = 'page'", 'join': '', 'orderby': 'wp_posts.ID DESC', 'limits': 'LIMIT 4',
                                   'fields': 'wp_posts.*', 'groupby': '', 'distinct': ''}},
                {'posts_clauses_request': {'where': " AND wp_posts.ID = 100001", 'fields': 'wp_posts.*'}}, {'posts_selection': 1},
                {'posts_request_ids': 'SELECT wp_posts.ID FROM wp_posts WHERE wp_posts.ID IN (100020, 100001) ORDER BY wp_posts.ID'},
                {'found_posts_query': 'SELECT 42'}, {'posts_results': []}, {'posts_pre_query': None}, {'the_posts': []}):
        out.append({'vars': base, 'main': False, 'filters': flt, 'calls': clause_calls})
        out.append({'vars': dict(base, suppress_filters=True), 'main': False, 'filters': flt, 'calls': clause_calls})
    for vars_ in ({'feed': 'comments-rss2'}, {'p': 1, 'feed': 'comments-rss2'}, {'feed': 'comments-rss2', 'posts_per_page': 2}, {'p': 9999, 'feed': 'comments-rss2'}):
        calls = [{'fn': 'have_comments', 'args': []}]
        for _ in range(6):
            calls += [{'fn': 'have_comments', 'args': []}, {'fn': 'the_comment', 'args': []}]
        calls += [{'fn': 'have_comments', 'args': []}, {'fn': 'rewind_comments', 'args': []}, {'fn': 'next_comment', 'args': []},
                  {'fn': 'have_comments', 'args': []}, {'fn': 'the_comment', 'args': []}]
        out.append({'vars': vars_, 'main': True, 'snapshot': True, 'calls': calls})
    # Loop actions, counted: loop_start, loop_end, loop_no_results and the_post.
    for vars_ in ({'post_type': 'post', 'posts_per_page': 2}, {'post_type': 'post', 'name': 'nope-none'},
                  {'post_type': 'page', 'posts_per_page': 3, 'orderby': 'ID'}):
        calls = []
        for _ in range(5):
            calls += [{'fn': 'have_posts', 'args': []}, {'fn': 'the_post', 'args': []}]
        calls += [{'fn': 'have_posts', 'args': []}, {'fn': 'hook_counts', 'args': []}, {'fn': 'rewind_posts', 'args': []},
                  {'fn': 'have_posts', 'args': []}, {'fn': 'the_post', 'args': []}, {'fn': 'hook_counts', 'args': []}]
        out.append({'vars': vars_, 'main': True, 'counts': ['loop_start', 'loop_end', 'loop_no_results', 'the_post'], 'calls': calls})
    for vars_ in ({'feed': 'comments-rss2'}, {'p': 1, 'feed': 'comments-rss2'}):
        out.append({'vars': vars_, 'main': True, 'snapshot': True, 'counts': ['comment_loop_start'],
                    'calls': feed_calls + [{'fn': 'hook_counts', 'args': []}]})
    for flt in ({'content_pagination': ['one', 'two', 'three']}, {'content_pagination': []}):
        out.append({'vars': {'p': 1}, 'main': True, 'snapshot': True, 'filters': flt,
                    'calls': [{'fn': 'setup_postdata', 'args': [1]}, {'fn': 'setup_postdata', 'args': [2]}]})
    for prefix in ('+', '', '!'):
        out.append({'vars': {'s': 'alpha -beta +gamma !delta', 'post_type': 'post'}, 'main': False, 'filters': {'wp_query_search_exclusion_prefix': prefix},
                    'calls': [{'fn': 'query_request', 'args': []}, {'fn': 'query_post_ids', 'args': []}, {'fn': 'query_found_posts', 'args': []}]})
    # the_preview filter on a singular preview query by a user who can edit_post.
    out.append({'vars': {'p': 1, 'preview': 'true'}, 'main': True, 'user_id': 1, 'counts': ['the_preview'],
                'calls': [{'fn': 'is_preview', 'args': []}, {'fn': 'query_post_ids', 'args': []}, {'fn': 'hook_counts', 'args': []}]})
    return out


U = 1000  # generated users 1001..1012; the fixture's users 1..10 stay


def user_setup(rng):
    setup = []
    for table in ('users', 'usermeta', 'options', 'posts', 'postmeta'):
        setup.append(f'CREATE TEMPORARY TABLE {{prefix}}api_probe_{table} LIKE {{prefix}}{table}')
        setup.append(f'INSERT INTO {{prefix}}api_probe_{table} SELECT * FROM {{prefix}}{table}')
        setup.append(f'ALTER TABLE {{prefix}}api_probe_{table} RENAME TO {{prefix}}{table}')
    rows, meta = [], []
    roles = ['subscriber', 'editor', 'author', 'contributor', 'administrator']
    for n in range(1, 13):
        uid = U + n
        login = rng.choice(['alice', 'bob', 'carol', 'dave', 'erin', 'frank']) + str(n)
        reg = '%04d-%02d-%02d %02d:%02d:%02d' % (rng.randint(2015, 2025), rng.randint(1, 12), rng.randint(1, 28), 1, 2, 3)
        rows.append(f"({uid},{esc(login)},'$wp$2y$10$y4l6RoXqKeFhxsLK/f6s0uMEsB9qWaLEYZSBwfyUeR.ctKZMTr10W',{esc(login)},{esc(login + '@example.test')},'',{esc(reg)},'',0,{esc(login.title())})")
        role = rng.choice(roles)
        meta.append(f"({uid},'nickname',{esc(login.title())})")
        meta.append(f"({uid},'first_name',{esc(rng.choice(['Al', 'Bo', '']))})")
        meta.append(f"({uid},'wp_capabilities',{esc('@@CAPS:' + role + '@@')})")
        meta.append(f"({uid},'wp_user_level',{esc(str(rng.randint(0, 10)))})")
    reqs = []
    for n in range(1, 7):
        rid = 1300 + n
        reqs.append(f"({rid},{1000 + n},'2024-01-01 00:00:00','2024-01-01 00:00:00','{{}}',{esc('r%d@example.test' % n)},'','request-pending',"
                    f"'closed','closed','','export_personal_data','','','2024-01-01 00:00:00','2024-01-01 00:00:00','',0,'',0,'user_request','',0)")
    setup.append('INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,comment_count) VALUES ' + ','.join(reqs))
    setup.append('INSERT INTO {prefix}users (ID,user_login,user_pass,user_nicename,user_email,user_url,user_registered,'
                 'user_activation_key,user_status,display_name) VALUES ' + ','.join(rows))
    setup.append('INSERT INTO {prefix}usermeta (user_id,meta_key,meta_value) VALUES ' + ','.join(meta))
    return setup


def user_calls(rng):
    out = []

    def call(fn, *args, filters=None, uids=None, ids=None, counts=None):
        item = {'fn': fn, 'args': list(args)}
        if filters:
            item['filters'] = filters
        if uids is not None:
            item['uids'] = uids
        if ids is not None:
            item['ids'] = ids
        if counts:
            item['counts'] = list(counts)
        out.append(item)

    for name in ['admin', 'ab', 'Admin', 'a b', 'a_b.c-d@e', '', '0', '<b>x</b>', 'a%20b', 'user name', 'x' * 60, 'A@B.com',
                 'tab\tx', '  lead', 'ok-name_1', "o'neil", 'a&b']:
        call('validate_username', name)
        call('validate_username', name, filters={'validate_username': True})
    call('wp_get_password_hint')
    call('wp_get_password_hint', filters={'password_hint': 'custom hint'})
    for user in (None, 1, 5):
        call('wp_get_user_contact_methods', user)
        call('_wp_get_user_contactmethods', user)
        call('_get_additional_user_keys', user)
        call('wp_get_user_contact_methods', user, filters={'user_contactmethods': {'twitter': 'Twitter', 'url2': 'Site'}})
        call('_get_additional_user_keys', user, filters={'user_contactmethods': {'twitter': 'Twitter', '7': 'Seven'}})
    call('get_user_count')
    call('get_user_count', filters={'pre_option_user_count': 12})
    call('get_user_count', filters={'pre_option_user_count': '7'})
    call('wp_is_large_user_count')
    call('wp_is_large_user_count', filters={'pre_option_user_count': 20000})
    call('wp_is_large_user_count', filters={'pre_option_user_count': 10000})
    call('wp_is_large_user_count', filters={'wp_is_large_user_count': True})
    ids = [1, 2, 4, 10, U + 1, U + 7, 0, 99999, -1, '3', ' 5', 'x']
    for uid in ids:
        call('wp_is_password_reset_allowed_for_user', uid)
        call('is_user_member_of_blog', uid)
        for all_ in (False, True):
            call('get_blogs_of_user', uid, all_)
    call('wp_is_password_reset_allowed_for_user', 2, filters={'allow_password_reset': False})
    for filtered in ([], {'a': 1}, None):
        call('get_blogs_of_user', 1, filters={'get_blogs_of_user': filtered})
    for filtered in (True, False):
        call('is_user_member_of_blog', 1, filters={'is_user_member_of_blog': filtered})
        call('is_user_member_of_blog', 99999, filters={'is_user_member_of_blog': filtered})
    call('get_blogs_of_user', 1, filters={'pre_get_blogs_of_user': []})
    call('get_blogs_of_user', 1, filters={'pre_get_blogs_of_user': {'a': 1}})
    def single_usermeta_join(a):
        # The tables are TEMPORARY here, and MySQL cannot join one to itself: a second usermeta join fails on both sides.
        groups = [bool(a.get('meta_key') or a.get('meta_value')), 'meta_query' in a, bool(a.get('role')), 'role__in' in a, 'role__not_in' in a,
                  a.get('who') == 'authors', 'capability' in a]
        return sum(groups) < 2 and a.get('fields') in (None, 'all', 'ID')

    arg_pool = {
        'role': ['administrator', 'subscriber', 'editor', 'nope', ''], 'role__in': [['editor', 'author'], ['nope']],
        'role__not_in': [['administrator'], ['subscriber', 'editor']], 'search': ['alice*', '*bob*', 'wprs_admin', 'carol1', 'nope*', '*@example.test'],
        'search_columns': [['user_login'], ['user_email'], ['user_login', 'user_nicename']], 'orderby': ['ID', 'login', 'user_login', 'registered', 'display_name', 'nicename', 'email', 'name', 'include', 'user_registered'],
        'order': ['ASC', 'DESC'], 'include': [[1, 2, 3], [U + 1, U + 2, 9999], '1,2'], 'exclude': [[1, 2, 3], [U + 3]],
        'number': [3, 5, -1, 0], 'offset': [1, 4], 'paged': [2], 'fields': ['ID', 'all', 'user_login', 'user_email', 'display_name'],
        'meta_key': ['nickname', 'first_name', 'nope'], 'meta_value': ['Al', 'Bo', 'Alice1'], 'login': ['alice1', 'wprs_admin'],
        'login__in': [['alice1', 'bob2']], 'nicename': ['bob2'], 'nicename__in': [['carol3', 'wprs_editor']],
        'who': ['authors'], 'blog_id': [1, 0], 'capability': [['edit_posts'], 'manage_options'],
        'count_total': [True], 'meta_query': [[{'key': 'first_name', 'value': 'Al'}]],
    }
    for _ in range(120):
        args = {k: rng.choice(v) for k, v in rng.sample(list(arg_pool.items()), rng.randint(0, 4))}
        call('get_users', args)
        if args and single_usermeta_join(args):  # new WP_User_Query( [] ) does not query
            call('user_query_info', args)
        if single_usermeta_join(args):
            call('user_query_info', dict(args, count_total=False))
            call('user_query_info', dict(args, number=2, orderby='ID', fields='ID'))
    for extra in ({'meta_value': 'Al'}, {'meta_key': 'first_name', 'meta_value': 'Al'}, {'meta_key': 'first_name'}, {'meta_key': 'first_name', 'meta_value': 'Al', 'meta_compare': '!='},
                  {'meta_value': 'Al', 'role': 'editor'}, {'meta_value': 'Al', 'meta_query': [{'key': 'first_name', 'value': 'Al'}]},
                  {'meta_key': 'first_name', 'meta_value': 'Al', 'role': 'editor', 'who': 'authors'}, {'meta_value': 'Al', 'who': 'authors'}):
        if single_usermeta_join(extra):
            call('user_query_info', extra)
    call('get_users')
    call('get_users', 'role=administrator&fields=ID')
    for filters in ({'user_search_columns': ['user_email']}, {'user_search_columns': ['ID', 'display_name']},
                    {'found_users_query': 'SELECT 42'}, {'users_pre_query': None}, {'pre_get_users': 1, 'pre_user_query': 1}):
        call('user_query_info', {'search': '*a*', 'number': 2}, filters=filters)
        call('get_users', {'search': '1', 'orderby': 'ID'}, filters=filters)
    ops = [['get', 'role'], ['get', 'number'], ['get', 'nope'], ['set', 'role', 'editor'], ['get', 'role'], ['set', 'nope', 5], ['get', 'nope'],
           ['__get', 'results'], ['__get', 'total_users'], ['__get', 'nope'], ['__set', 'results', [1, 2]], ['__get', 'results'],
           ['__set', 'total_users', 9], ['__get', 'total_users'], ['__set', 'nope', 1], ['__isset', 'results'], ['__isset', 'total_users'],
           ['__isset', 'nope'], ['__unset', 'nope'], ['__call', 'get_something'], ['groups', {}], ['groups', {'orderby': 'post_count'}],
           ['groups', {'has_published_posts': True}], ['groups', {'orderby': ['ID', 'post_count']}], ['groups', {'orderby': 'login, post_count'}],
           ['get', ''], ['get', 5], ['set', 7, 'seven'], ['get', '7']]
    for args in ({'fields': 'ID', 'number': 3, 'orderby': 'ID'}, {'fields': 'ID', 'search': 'alice*'}, {}):
        call('user_query_ops', args, ops, filters={'wp_trigger_error_trigger_error': False})
    for uid in (U + 1, U + 2, 1, 2, 3, str(U + 1), ' %d' % (U + 2), '%d.5' % (U + 1), float(U + 1) + .5, 0, -1, '-3', 'abc', '', None, True, False, 999999999, '1e1', [1], '0x1A'):
        call('get_user', uid)
    for uid in [U + 1, U + 2, 3]:
        call('add_user_meta', uid, 'color', 'red', uids=[uid])
        call('add_user_meta', uid, 'color', 'blue', True, uids=[uid])
        call('add_user_meta', uid, 'color', 'blue', False, uids=[uid])
        call('add_user_meta', uid, '', 'x', uids=[uid])
        call('update_user_meta', uid, 'color', 'green', uids=[uid])
        call('update_user_meta', uid, 'color', 'green', uids=[uid])
        call('update_user_meta', uid, 'newkey', {'a': 1, 'b': [1, 2]}, uids=[uid])
        call('update_user_meta', uid, 'newkey', [], uids=[uid])
        call('delete_user_option', uid, 'capabilities', uids=[uid])
        call('delete_user_option', uid, 'nickname', True, uids=[uid])
        call('delete_user_option', uid, 'missing', uids=[uid])
    secret = '$wp$2y$10$y4l6RoXqKeFhxsLK/f6s0uMEsB9qWaLEYZSBwfyUeR.ctKZMTr10W'
    site = {'pre_option_siteurl': 'http://site.test', 'pre_option_home': 'http://site.test'}
    for fn in ('wp_authenticate_username_password', 'wp_authenticate_email_password'):
        for first in (None, {'user': 3}, {'error': [['pre', 'Earlier error']]}):
            for login in ('wprs_admin', 'ALICE1', 'alice1@example.test', 'nobody', '', '0', ' alice1 ', '<b>x</b>', "o'x", 'nobody@example.test', 'not-an-email'):
                for pw in ('secret', 'wrong', '', '0', 'x' * 5000):
                    call(fn, first, login, pw, filters=site)
    # The wp_authenticate_user filter: a WP_Error stops the check, another WP_User takes over.
    for fn in ('wp_authenticate_username_password', 'wp_authenticate_email_password'):
        login = 'wprs_admin' if fn.endswith('username_password') else 'alice1@example.test'
        call(fn, None, login, 'secret', filters=dict(site, wp_authenticate_user={'__wp_error': ['blocked', 'Blocked by filter']}))
        call(fn, None, login, 'wrong', filters=dict(site, wp_authenticate_user={'__wp_error': ['blocked', 'Blocked by filter']}))
        call(fn, None, login, 'secret', filters=dict(site, wp_authenticate_user={'__wp_user': 1}))
        call(fn, None, login, 'secret', filters=dict(site, wp_authenticate_user={'__wp_user': 2}))
    for uid in (0, 1, 2, 4, 10, U + 1, U + 5, 99999, -1):
        call('setup_userdata', uid)
    values = ['plain', '<b>x</b> & "q" \'s', 'http://a.test/?a=1&b=2', 'javascript:alert(1)', '', '0', 'caf\u00e9', 12, '12abc', ['arr'], None, True,
              'line1\nline2', 'a\\b']
    # Core's default filters (kses, sanitize_email, ...) are not registered on this side, so fields
    # that have them are checked in the contexts that do not reach them.
    neutral = ('ID', 'foo', 'user_foo', 'xuser_y')
    defaulted = ('description', 'user_url', 'nickname', 'user_login', 'display_name', 'user_email')
    for field in neutral + defaulted:
        for context in ('raw', 'edit', 'db', 'display', 'attribute', 'js', 'other', ''):
            if field in defaulted and context in ('db', 'display', 'other', ''):
                continue
            if field == 'user_email' and context in ('attribute', 'js'):
                continue
            for value in rng.sample(values, 5):
                call('sanitize_user_field', field, value, rng.choice([0, 3, '5']), context)
    call('sanitize_user_field', 'user_url', 'http://a.test/', 3, 'display', filters={'user_url': 'http://f2.test/'})
    call('sanitize_user_field', 'foo', 'x', 3, 'display', filters={'user_foo': 'shown'})
    call('sanitize_user_field', 'user_foo', 'x', 3, 'display', filters={'user_foo': 'shown2'})
    call('sanitize_user_field', 'description', 'text', 3, 'edit', filters={'edit_user_description': 'ed'})
    call('sanitize_user_field', 'foo', 'text', 3, 'db', filters={'pre_user_foo': 'dbval'})
    call('sanitize_user_field', 'user_foo', 'text', 3, 'db', filters={'pre_user_foo': 'dbval2'})
    import hashlib
    h = lambda t: hashlib.sha256(t.encode()).hexdigest()
    live, dead = 4102444800, 1000000000
    # Application passwords: seeded per side (the fast hash is keyed, not salted).
    api = {'application_password_is_api_request': True}
    avail = {'application_password_is_api_request': True, 'wp_is_application_passwords_available': True}
    for login in ('wprs_admin', 'wprs_editor'):
        uid = login
        items = [{'uuid': 'uuid-%s-a' % login, 'name': 'A', 'raw': 'abcdEFGH1234ijklMNOP5678', 'age': None},
                 {'uuid': 'uuid-%s-b' % login, 'name': 'B', 'raw': 'qrstUVWX9012yzabCDEF3456', 'age': 100},
                 {'uuid': 'uuid-%s-c' % login, 'name': 'C', 'raw': 'ghijKLMN7890opqrSTUV1234', 'age': 200000}]
        call('seed_app_passwords', uid, items)
        for on in (1, 0, 1):
            call('set_option', 'using_application_passwords', on)
            for flt in ({}, api, avail, dict(avail, wp_is_application_passwords_available_for_user=False),
                        dict(avail, application_password_failed_authentication=1, application_password_did_authenticate=1)):
                for who in (None, {'user': U + 3}, {'error': [['e', 'm']]}):
                    for name, pw in ((login, 'abcd EFGH 1234 ijkl MNOP 5678'), ('nobody', 'x'), ('nobody@example.test', 'x'),
                                     (login + '@example.test', 'qrstUVWX9012yzabCDEF3456'), (login, 'wrong'),
                                     (login, 'ghij-KLMN-7890-opqr-STUV-1234'), (login, ''), ('', '')):
                        call('wp_authenticate_application_password', who, name, pw, filters=flt)
                    call('app_password_state', uid)
            for inp in (False, 0, '', None, 7):
                for au, pw in ((None, None), (login, 'abcdEFGH1234ijklMNOP5678'), (login, None), (None, 'x'), (login, 'bad')):
                    for flt in ({}, avail):
                        call('wp_validate_application_password', inp, au, pw, filters=flt)
            call('app_password_state', uid)
        call('seed_app_passwords', uid, [])  # keep timestamps out of later user dumps
    for field in ('login', 'slug', 'email', 'id', 'ID'):
        for uid in (1, 3, U + 1, U + 5, U + 12):
            for mode in ('exact', 'upper', 'pad', 'html'):
                call('get_data_by_user', field, uid, mode)
        for value in (1, '1', ' 3', '3 ', U + 2, 0, '0', '', -1, 'wprs_admin', 'WPRS_ADMIN', ' wprs_admin ', 'nobody', 'a<b>c', 1.5, True, False, 'x' * 100):
            call('get_data_by', field, value)
    call('get_data_by', 'nope', 'wprs_admin')
    for uid in (1, 3, U + 1, U + 6, U + 12, 999999):
        call('wp_user_to_array', uid)
        for key in ('ID', 'id', 'user_login', 'user_email', 'display_name', 'user_pass', 'nickname', 'first_name', 'last_name', 'user_firstname', 'user_lastname',
                    'description', 'user_description', 'user_level', 'wp_user_level', 'wp_capabilities', 'capabilities', 'roles', 'nope', '0', 'User_Login', 'NICKNAME',
                    'wp_usersettings', 'wp_user-settings', 'session_tokens', 'color'):
            if key != '0':  # every meta value raw: PHP serializes arrays, Rust stores JSON
                call('wp_user_get', uid, key)
            call('wp_user_isset', uid, key)
    for ids, extra, pre in (([1, 3], [], []), ([U + 1, U + 2, U + 3], [U + 9], []), ([U + 1, 999999], [], [U + 1]), ([], [U + 1], []), ([1, 1, 3, 3], [], [3]),
                            ([U + 4, U + 5], [U + 6], [U + 4, U + 5]), ([10, 2, 4], [1], [])):
        call('cache_users_op', ids, extra, pre)
    # WP_User role and capability writes over generated users (caps are JSON on the Rust side).
    for uid in (U + 1, U + 2, U + 3, U + 4):
        for role in ('editor', 'author', 'nope', '', 'administrator', 'subscriber', 'editor'):
            call('user_caps_op', 'add_role', uid, role, uids=[uid])
            call('user_caps_op', 'remove_role', uid, role, uids=[uid])
        for role in ('editor', 'subscriber', 'nope', 'editor'):
            call('user_caps_op', 'set_role', uid, role, uids=[uid])
        for cap, grant in (('edit_posts', True), ('delete_posts', False), ('custom_cap', True), ('edit_posts', False), ('10', True)):
            call('user_caps_op', 'add_cap', uid, cap, grant, uids=[uid])
        for cap in ('edit_posts', 'custom_cap', 'nope', 'editor', 'subscriber'):
            call('user_caps_op', 'remove_cap', uid, cap, uids=[uid])
        call('user_caps_op', 'add_role', uid, 'author', uids=[uid])
        call('user_caps_op', 'remove_all_caps', uid, uids=[uid])
        call('user_caps_op', 'add_role', uid, 'contributor', uids=[uid])
    sess_cookie = {h('tokA'): {'expiration': live, 'login': 5}}
    for uid in (U + 1, U + 2, 3):
        call('update_user_meta', uid, 'session_tokens', sess_cookie, uids=[uid])
        for spec in ({'uid': uid, 'exp': 3600, 'token': 'tokA'}, {'uid': uid, 'exp': -100, 'token': 'tokA'}, {'uid': uid, 'exp': 3600, 'token': 'nope'},
                     'garbage', 'a|b|c', '0', '', None):
            for user, name, pw in ((None, '', ''), (None, 'x', ''), (None, '', 'x'), ({'user': U + 4}, '', ''), ({'error': [['e', 'm']]}, '', ''),
                                   ({'error': [['e', 'm']]}, 0, '0')):
                call('wp_authenticate_cookie', user, name, pw, spec, uids=[uid])
        for state in (None, {'kind': 'user', 'id': uid}, {'kind': 'object', 'id': uid}, {'kind': 'object', 'id': 999999}, {'kind': 'junk'}):
            for auth, logged in (({'uid': uid, 'exp': 3600, 'token': 'tokA'}, None), (None, {'uid': uid, 'exp': 3600, 'token': 'tokA'}),
                                 ({'uid': uid, 'exp': -100, 'token': 'tokA'}, None), ({'uid': uid, 'exp': 3600, 'token': 'nope'}, None),
                                 ('junk', 'junk'), (None, None)):
                call('_wp_get_current_user', state or {}, auth, logged, uids=[uid])
        call('update_user_meta', uid, 'session_tokens', {}, uids=[uid])
        call('wp_authenticate_cookie', None, '', '', {'uid': uid, 'exp': 3600, 'token': 'tokA'}, uids=[uid])
    for uid in (U + 1, U + 2, 3, U + 3):
        sess = {h('tokA'): {'expiration': live, 'ip': '1.2.3.4', 'ua': 'UA', 'login': 5}, h('tokB'): {'expiration': live, 'login': 6},
                h('tokOld'): {'expiration': dead, 'login': 1}, h('tokC'): live}
        call('update_user_meta', uid, 'session_tokens', sess, uids=[uid])
        call('wp_get_all_sessions', uid, 'tokA', uids=[uid])
        call('wp_destroy_other_sessions', uid, 'tokA', uids=[uid])
        call('wp_get_all_sessions', uid, 'tokA', uids=[uid])
        call('update_user_meta', uid, 'session_tokens', sess, uids=[uid])
        call('wp_destroy_other_sessions', uid, 'gone', uids=[uid])
        call('wp_get_all_sessions', uid, 'tokA', uids=[uid])
        call('update_user_meta', uid, 'session_tokens', sess, uids=[uid])
        call('wp_destroy_current_session', uid, 'tokB', uids=[uid])
        call('wp_destroy_current_session', uid, '', uids=[uid])
        call('wp_destroy_current_session', uid, 'tokB', uids=[uid])
        call('wp_get_all_sessions', uid, 'tokA', uids=[uid])
        call('wp_destroy_all_sessions', uid, 'tokA', uids=[uid])
        call('wp_get_all_sessions', uid, 'tokA', uids=[uid])
    call('wp_get_all_sessions', 0, 'x')
    call('wp_destroy_all_sessions', 0, 'x', uids=[0])
    for uid, login in ((U + 1, 'dave1'), (3, 'wprs_editor')):
        pass
    logins = {U + 1: None, U + 2: None, 3: 'wprs_editor'}
    for uid in (U + 1, U + 2, 3, 99999):
        call('password_reset_roundtrip', uid, uids=[uid])
    for uid, login in ((3, 'wprs_editor'), (4, 'wprs_author')):
        for age in (10, 90000):
            call('set_activation_key', uid, 'Abc123', age, uids=[uid])
            for key in ('Abc123', 'Abc-123!', 'wrong', '', '0'):
                call('check_password_reset_key', key, login, uids=[uid])
            call('check_password_reset_key', 'Abc123', 'nobody', uids=[uid])
            call('check_password_reset_key', 'Abc123', login.upper(), uids=[uid])
        call('set_activation_key', uid, 'rawkey', 0, 'raw', uids=[uid])
        call('check_password_reset_key', 'rawkey', login, uids=[uid])
        call('set_activation_key', uid, '', 0, 'raw', uids=[uid])
        call('check_password_reset_key', 'rawkey', login, uids=[uid])
        call('set_activation_key', uid, 'Abc123', 5, uids=[uid])
        call('check_password_reset_key', 'Abc123', login, uids=[uid], filters={'password_reset_expiration': 2})
    for uid in (U + 3, U + 4):
        call('set_activation_key', uid, 'k1', 5, uids=[uid])
        call('reset_password', uid, 'new pass 1', uids=[uid])
        call('reset_password', uid, 'second', uids=[uid])
    # WP_User_Request::__construct on untouched fixture user_request posts and missing ID
    for rid in (1301, 1302, 1303, 999999):
        call('wp_user_request_new', rid)
    for rid in (1301, 1302, 1303):
        for age, status in ((10, 'request-pending'), (90000, 'request-pending'), (10, 'request-failed'), (10, 'request-confirmed'), (10, 'request-completed')):
            call('set_request_key', rid, 'ReqKey1', age, status, ids=[rid])
            for key in ('ReqKey1', 'other', '', '0'):
                call('wp_validate_user_request_key', rid, key, ids=[rid])
    call('wp_validate_user_request_key', 1304, 'ReqKey1', ids=[1304])
    call('wp_validate_user_request_key', 1304, '', ids=[1304])
    call('set_request_key', 1305, 'k', 5, 'request-pending', ids=[1305])
    call('wp_validate_user_request_key', 1305, 'k', ids=[1305], filters={'user_request_key_expiration': 2})
    for rid in (1306,):
        call('wp_generate_user_request_key', rid, ids=[rid])
    for rid in (1301, 1302, 1303, 1304, 999999):
        call('_wp_privacy_account_request_confirmed_message', rid, ids=[rid])
    call('_wp_privacy_account_request_confirmed_message', 1301, filters={'user_request_action_confirmed_message': 'x'})
    for rid, status in ((1301, 'request-pending'), (1302, 'request-failed'), (1303, 'request-completed'), (1304, 'request-confirmed'), (999999, 'x')):
        if rid < 9999:
            call('set_request_key', rid, 'k', 5, status, ids=[rid])
        call('_wp_privacy_account_request_confirmed', rid, ids=[rid])
        call('_wp_privacy_account_request_confirmed', rid, ids=[rid])
    for opts in ({}, {'html': False}, {'style': 'plain'}, {'show_fullname': True}, {'exclude_admin': False}, {'orderby': 'ID', 'order': 'DESC', 'number': 5},
                 {'include': [1, 2, 3, U + 1]}, {'exclude': [1, 2]}, {'show_fullname': True, 'html': False, 'number': 4},
                 {'orderby': 'registered', 'style': 'x'}, {'orderby': 'login', 'number': 3}):
        call('wp_list_users', opts)
        call('wp_list_users', opts, filters={'wp_list_users_args': {'fields': 'ID', 'orderby': 'ID', 'number': 2}})
    for name in ('clean_user_cache', 'update_user_caches'):
        for ids in ([1], [1, 2, 3], [U + 1, U + 2], [99999], [1, 99999, U + 1], []):
            for opts in ({}, {'prep': ids}, {'prep': [1, 2, 3, U + 1]}, {'prep': [2]}):
                call('user_cache_op', name, ids, opts)
    for opts in ({}, {'prep': [1, 2]}):
        call('user_cache_op', 'wp_cache_set_users_last_changed', [1, 2], opts)
    call('wp_authenticate_spam_check', None)
    call('wp_authenticate_spam_check', {'user': 3})
    call('wp_is_application_passwords_supported')
    call('wp_is_application_passwords_available')
    call('wp_is_application_passwords_available', filters={'wp_is_application_passwords_available': True})
    call('add_user_meta', 'x', 'k', 'v', uids=[])
    call('add_user_meta', 0, 'k', 'v', uids=[])
    call('update_user_meta', -3, 'k', 'v', uids=[3])
    call('delete_user_option', 0, 'k', uids=[])
    # wp_insert_user: each case a distinct user, with the free-text name filters and error paths.
    inserted = 0

    def fresh(**extra):
        nonlocal inserted
        inserted += 1
        base = {'user_login': 'ins%d' % inserted, 'user_pass': 'pw%d' % inserted, 'user_email': 'ins%d@example.test' % inserted}
        base.update(extra)
        return base

    for extra in ({}, {'nickname': 'Nick'}, {'first_name': 'Ada'}, {'last_name': 'Lovelace'}, {'first_name': 'Ada', 'last_name': 'Lovelace'},
                  {'display_name': 'Shown'}, {'first_name': 'A<b>d</b>a', 'last_name': 'L"v'}, {'user_nicename': 'Custom Slug'},
                  {'user_url': 'http://example.test/x'}, {'user_url': 'javascript:alert(1)'}, {'user_url': 'example.test/y'},
                  {'description': 'About <b>me</b> <script>x</script>'}, {'role': 'editor'}, {'role': ''}, {'role': 'nope'},
                  {'user_registered': '2020-01-02 03:04:05'}, {'locale': 'en_US'}, {'locale': 'site-default'},
                  {'user_login': 'New User'}, {'user_login': "o'neil"}, {'user_login': '<b>tag</b>'}, {'user_login': ''}, {'user_login': 'x' * 61},
                  {'user_login': 'wprs_admin'}, {'user_email': 'alice1@example.test'}, {'user_email': ''}, {'user_email': 'not-an-email'},
                  {'user_nicename': 'x' * 51}, {'user_nicename': ''}, {'user_url': 'http://example.test/' + 'a' * 100},
                  {'nickname': '0', 'first_name': '0'}, {'display_name': '0'}, {'nickname': 'Dup', 'user_nicename': 'ins1'}):
        call('wp_insert_user', fresh(**extra), uids=[])
    for hook in ('pre_user_nickname', 'pre_user_first_name', 'pre_user_last_name', 'pre_user_display_name', 'pre_user_login', 'pre_user_nicename',
                 'pre_user_email', 'pre_user_url', 'pre_user_description'):
        call('wp_insert_user', fresh(first_name='F', last_name='L'), filters={hook: 'Filtered'}, uids=[])
        call('wp_insert_user', fresh(), filters={hook: ''}, uids=[])
    call('wp_insert_user', fresh(), filters={'illegal_user_logins': ['ins%d' % (inserted + 1)]}, uids=[])
    call('wp_insert_user', fresh(), filters={'pre_option_default_role': 'author'}, uids=[])
    call('wp_insert_user', fresh(), filters={'pre_option_default_role': ''}, uids=[])
    # Generic $userdata keys: profile flags, meta_input, activation key, backslashes, hooks.
    for extra in ({'rich_editing': 'false'}, {'syntax_highlighting': 'false', 'infinite_scrolling': 'false'}, {'comment_shortcuts': 'true'},
                  {'comment_shortcuts': 'false'}, {'admin_color': 'Midnight!<>'}, {'use_ssl': 1}, {'show_admin_bar_front': 'false'},
                  {'meta_input': {'custom_one': 'a', 'custom_two': ['x', 'y']}}, {'meta_input': {'nickname': 'Overridden'}},
                  {'user_activation_key': 'abc123'}, {'user_url': 'http://example.test/with\\slash'}, {'display_name': 'Back\\slash'},
                  {'user_nicename': 'Nice Name 2'}, {'user_login': 'a' * 60}, {'user_email': 'MiXed@Example.TEST'}, {'user_pass': 'x', 'role': 'subscriber'},
                  {'spam': 1}, {'spam': 0}, {'user_registered': ''}, {'first_name': '0', 'last_name': 'Z'}, {'nickname': '0'}):
        call('wp_insert_user', fresh(**extra), uids=[])
    for hook in ('wp_pre_insert_user_data', 'insert_user_meta', 'insert_custom_user_meta', 'user_contactmethods'):
        call('wp_insert_user', fresh(), filters={hook: {'k': 'v'}}, uids=[])
    call('wp_insert_user', fresh(), filters={'wp_pre_insert_user_data': []}, uids=[])
    call('wp_insert_user', fresh(), filters={'pre_user_nicename': ''}, uids=[])
    call('wp_insert_user', fresh(), filters={'pre_user_email': 'forced@example.test'}, uids=[])
    call('wp_insert_user', fresh(), filters={'pre_user_url': 'http://forced.test'}, uids=[])
    # The update path through an ID.
    for target in (U + 2, U + 3):
        for extra in ({'first_name': 'Upd'}, {'user_email': 'changed%d@example.test' % target}, {'role': 'editor'},
                      {'meta_input': {'upd_key': 'v1'}}, {'user_activation_key': 'k'}, {'display_name': ''}, {'user_nicename': 'upd-nice-%d' % target},
                      {'spam': 0}, {'user_login': 'ignored-login'}):
            call('wp_insert_user', dict(extra, ID=target, user_login=extra.get('user_login', 'ignored')), uids=[target])
    call('wp_insert_user', {'ID': 999999, 'user_login': 'x'}, uids=[])
    # Hook firings: counted on both sides.
    hooks = ['user_register', 'profile_update', 'make_ham_user', 'make_spam_user', 'wp_set_password', 'wp_update_user']
    call('wp_insert_user', fresh(), uids=[], counts=hooks)
    call('wp_insert_user', dict(ID=U + 4, user_login='ignored', first_name='Counted'), uids=[U + 4], counts=hooks)
    call('wp_insert_user', dict(ID=U + 4, user_login='ignored', spam=0), uids=[U + 4], counts=hooks)
    call('wp_insert_user', dict(ID=U + 4, user_login='ignored', spam='1'), uids=[U + 4], counts=hooks)
    call('wp_update_user', U + 5, {'first_name': 'Counted'}, uids=[U + 5], counts=hooks)
    call('wp_update_user', U + 5, {'user_url': 'http://counted.test'}, uids=[U + 5], counts=hooks)
    call('wp_insert_user', {'ID': U + 2, 'user_email': 'alice1@example.test', 'user_login': 'x'}, uids=[U + 2])
    # wp_update_user over the generated users.
    for uid in (U + 3, U + 4, U + 5):
        for fields in ({'display_name': 'Updated'}, {'first_name': 'Fn', 'last_name': 'Ln'}, {'nickname': 'NN'}, {'user_url': 'http://u.test/p'},
                       {'description': 'D <i>x</i><script>y</script>'}, {'user_email': 'upd%d@example.test' % uid}, {'user_email': 'alice1@example.test'},
                       {'user_email': ''}, {'user_email': 'bad'}, {'user_nicename': 'New Slug %d' % uid}, {'user_nicename': 'x' * 60},
                       {'role': 'editor'}, {'role': ''}, {'user_registered': '2019-05-06 07:08:09'}, {'rich_editing': 'false'}, {'locale': 'en_US'},
                       {'user_pass': 'newpass'}, {}, {'first_name': 'F', 'display_name': ''}):
            call('wp_update_user', uid, fields, uids=[])
    for uid in (0, 99999, -3):
        call('wp_update_user', uid, {'display_name': 'x'}, uids=[])
    for hook in ('pre_user_display_name', 'pre_user_first_name', 'pre_user_nickname', 'pre_user_url', 'pre_user_description'):
        call('wp_update_user', U + 6, {'first_name': 'F', 'nickname': 'N', 'description': 'D', 'user_url': 'http://a.test', 'display_name': 'X'}, filters={hook: 'Filtered'}, uids=[])
    call('wp_update_user', U + 6, {'display_name': 'Action Hook'}, uids=[], counts=['wp_update_user'])
    call('_wp_get_current_user', {}, None, None, filters={'determine_current_user@25': 1})
    call('_wp_get_current_user', {}, None, None, filters={'determine_current_user@25': False})
    call('count_users', 'time', None, filters={'pre_count_users': {'total_users': 99, 'avail_roles': {'administrator': 99}}})
    call('count_many_users_posts', [1, 2], 'post', False, filters={'pre_count_many_users_posts': {'1': '7', '2': '0'}})
    call('seed_app_passwords', 'wprs_admin', [{'uuid': 'uuid-hook-test', 'name': 'H', 'raw': 'abcdEFGH1234ijklMNOP5678', 'age': None}])
    call('wp_authenticate_application_password', None, 'wprs_admin', 'abcdEFGH1234ijklMNOP5678', filters=avail, counts=['wp_authenticate_application_password_errors'])
    call('seed_app_passwords', 'wprs_admin', [])
    # new_user_email_admin_notice
    call('new_user_email_admin_notice', 'profile.php', True, U + 1)
    call('update_user_meta', U + 1, '_new_email', {'hash': 'abc', 'newemail': 'new<1>@example.test'})
    call('new_user_email_admin_notice', 'profile.php', True, U + 1)
    call('new_user_email_admin_notice', 'profile.php', False, U + 1)
    call('new_user_email_admin_notice', 'index.php', True, U + 1)
    # password_reset / after_password_reset actions
    call('reset_password_call', U + 7, 'NewPass!23', counts=['password_reset', 'after_password_reset'])
    # wp_user_personal_data_exporter + wp_privacy_additional_user_profile_data
    call('wp_user_personal_data_exporter', 'nobody@example.test')
    call('wp_user_personal_data_exporter', 'alice1@example.test')
    call('wp_user_personal_data_exporter', 'alice1@example.test',
         filters={'wp_privacy_additional_user_profile_data': [{'name': 'Custom Field', 'value': '42'}]})
    # wp_user_request_action_description + user_request_action_description
    for act in ('export_personal_data', 'remove_personal_data', 'custom_action'):
        call('wp_user_request_action_description', act)
    call('wp_user_request_action_description', 'export_personal_data', filters={'user_request_action_description': 'My Export'})
    # wp_send_user_request + action email filters
    call('reset_privacy_request', 1301, 'request-pending', 'export_personal_data')
    call('wp_send_user_request', 1301, filters=SITE)
    call('wp_send_user_request', 1301, filters=dict(SITE,
         user_request_action_email_subject='Custom Subj',
         user_request_action_email_content='Body ###DESCRIPTION### ###EMAIL###',
         user_request_action_email_headers='X-Test: 1'))
    call('wp_send_user_request', 999999, filters=SITE)
    # _wp_privacy_send_request_confirmation_notification + confirmed email filters
    call('reset_privacy_request', 1302, 'request-confirmed', 'export_personal_data')
    call('_wp_privacy_send_request_confirmation_notification', 1302, filters=SITE)
    call('reset_privacy_request', 1302, 'request-confirmed', 'remove_personal_data')
    call('_wp_privacy_send_request_confirmation_notification', 1302, filters=dict(SITE,
         user_request_confirmed_email_to='privacy@example.test',
         user_request_confirmed_email_subject='Confirmed Subj',
         user_request_confirmed_email_content='Confirmed ###USER_EMAIL### ###MANAGE_URL###',
         user_request_confirmed_email_headers='X-Confirmed: 1'))
    call('reset_privacy_request', 1302, 'request-confirmed', 'export_personal_data')
    call('_wp_privacy_send_request_confirmation_notification', 1302, filters=dict(SITE,
         user_confirmed_action_email_content='Legacy ###SITENAME###'))
    # _wp_privacy_send_erasure_fulfillment_notification + erasure email filters (current + deprecated)
    call('reset_privacy_request', 1303, 'request-completed', 'remove_personal_data')
    call('_wp_privacy_send_erasure_fulfillment_notification', 1303, filters=SITE)
    call('reset_privacy_request', 1303, 'request-completed', 'remove_personal_data')
    call('_wp_privacy_send_erasure_fulfillment_notification', 1303, filters=dict(SITE,
         user_erasure_fulfillment_email_to='erased@example.test',
         user_erasure_fulfillment_email_subject='Fulfilled Subj',
         user_erasure_fulfillment_email_content='Erased ###SITENAME###',
         user_erasure_fulfillment_email_headers='X-Erased: 1'))
    call('reset_privacy_request', 1303, 'request-completed', 'remove_personal_data')
    call('_wp_privacy_send_erasure_fulfillment_notification', 1303, filters=dict(SITE,
         user_erasure_complete_email_subject='Deprecated Subj',
         user_erasure_complete_email_headers='X-Deprecated: 1'))
    # wp_dropdown_users + wp_dropdown_users_args + wp_dropdown_users filters
    call('wp_dropdown_users', {'include': [1, 2, 3], 'orderby': 'ID', 'selected': 2, 'name': 'author'})
    call('wp_dropdown_users', {'include': [1, 2], 'orderby': 'ID', 'show_option_all': 'All', 'show_option_none': 'None'})
    call('wp_dropdown_users', {'include': [1, 2, 3], 'orderby': 'ID'}, filters={'wp_dropdown_users_args': {'include': [1], 'orderby': 'ID', 'fields': ['ID', 'user_login', 'display_name']}})
    call('wp_dropdown_users', {'include': [1], 'orderby': 'ID'}, filters={'wp_dropdown_users': '<select>custom</select>'})
    # register_new_user hooks: register_post, registration_errors, register_new_user
    reg_hooks = ['register_post@99', 'registration_errors@99', 'register_new_user@99']
    call('register_new_user', 'reguser1', 'reguser1@example.test', counts=reg_hooks)
    call('register_new_user', '', 'bad', counts=reg_hooks)
    call('register_new_user', 'reguser2', 'reguser2@example.test', filters={'registration_errors': {'__wp_error': ['blocked', 'Blocked']}}, counts=reg_hooks)
    # retrieve_password hooks: lostpassword_user_data, lostpassword_post, lostpassword_errors, retreive_password
    lp_hooks = ['lostpassword_user_data@99', 'lostpassword_post@99', 'lostpassword_errors@99', 'retreive_password@99']
    call('retrieve_password', 'alice1', counts=lp_hooks)
    call('retrieve_password', 'nobody_at_all', counts=lp_hooks)
    call('retrieve_password', 'alice1', filters={'lostpassword_user_data': False}, counts=lp_hooks)
    call('retrieve_password', 'alice1', filters={'lostpassword_errors': {'__wp_error': ['lp_blocked', 'No reset']}}, counts=lp_hooks)
    # wp_signon hooks: secure_signon_cookie, wp_authenticate, wp_login
    signon_hooks = ['secure_signon_cookie@99', 'wp_authenticate@99', 'wp_login@99']
    call('wp_signon', {'user_login': 'ins1', 'user_password': 'pw1', 'remember': False}, '', counts=signon_hooks)
    call('wp_signon', {'user_login': 'ins1', 'user_password': 'wrong', 'remember': False}, '', counts=signon_hooks)
    # WP_User_Meta_Session_Tokens: prepare_session, update_sessions, get_sessions, destroy_other_sessions, destroy_all_sessions, drop_sessions
    far = 2000000000
    call('session_tokens_op', 'prepare_session', U + 4, far)
    call('session_tokens_op', 'prepare_session', U + 4, {'expiration': far, 'ip': '127.0.0.1'})
    call('session_tokens_op', 'update_sessions', U + 4, {'v1': far, 'v2': {'expiration': far, 'ip': '10.0.0.1'}, 'expired': {'expiration': 1}}, uids=[U + 4])
    call('session_tokens_op', 'get_sessions', U + 4)
    call('session_tokens_op', 'destroy_other_sessions', U + 4, 'v2', uids=[U + 4])
    call('session_tokens_op', 'get_sessions', U + 4)
    call('session_tokens_op', 'destroy_all_sessions', U + 4, uids=[U + 4])
    call('session_tokens_op', 'get_sessions', U + 4)
    call('session_tokens_op', 'update_sessions', U + 5, {'va': {'expiration': far}}, uids=[U + 5])
    call('session_tokens_op', 'drop_sessions', 0, uids=[U + 4, U + 5])
    call('session_tokens_op', 'get_sessions', U + 5)
    # WP_Session_Tokens: all 18 remaining symbols + session_token_manager hook
    call('session_tokens_op', 'get_instance', U + 4, counts=['session_token_manager@99'])
    call('session_tokens_op', 'base_drop_sessions', 0)
    call('session_tokens_op', 'hash_token', U + 4, 'my-secret-token-1')
    call('session_tokens_op', 'is_still_valid', U + 4, {'expiration': far})
    call('session_tokens_op', 'is_still_valid', U + 4, {'expiration': 1})
    call('session_tokens_op', 'update', U + 4, 'tok-a', {'expiration': far, 'ip': '1.2.3.4'}, uids=[U + 4])
    call('session_tokens_op', 'update', U + 4, 'tok-b', {'expiration': far, 'ip': '5.6.7.8'}, uids=[U + 4])
    call('session_tokens_op', 'get', U + 4, 'tok-a')
    call('session_tokens_op', 'get', U + 4, 'tok-missing')
    call('session_tokens_op', 'verify', U + 4, 'tok-a')
    call('session_tokens_op', 'verify', U + 4, 'tok-missing')
    call('session_tokens_op', 'get_all', U + 4)
    call('session_tokens_op', 'destroy_others', U + 4, 'tok-b', uids=[U + 4])
    call('session_tokens_op', 'get_all', U + 4)
    call('session_tokens_op', 'destroy_others', U + 4, 'tok-missing', uids=[U + 4])
    call('session_tokens_op', 'get_all', U + 4)
    call('session_tokens_op', 'update', U + 4, 'tok-c', {'expiration': far}, uids=[U + 4])
    call('session_tokens_op', 'destroy', U + 4, 'tok-c', uids=[U + 4])
    call('session_tokens_op', 'get_all', U + 4)
    call('session_tokens_op', 'update', U + 4, 'tok-d', {'expiration': far}, uids=[U + 4])
    call('session_tokens_op', 'destroy_all', U + 4, uids=[U + 4])
    call('session_tokens_op', 'get_all', U + 4)
    call('session_tokens_op', 'update', U + 5, 'tok-e', {'expiration': far}, uids=[U + 5])
    call('session_tokens_op', 'destroy_all_for_all_users', 0, uids=[U + 4, U + 5], counts=['session_token_manager@99'])
    call('session_tokens_op', 'get_all', U + 5)
    # WP_Role (3), WP_Roles (10), capabilities.php (6)
    call('roles_op', 'wp_role_has_cap', 'editor', {'edit_posts': True, 'manage_options': False}, 'edit_posts', counts=['role_has_cap@99'])
    call('roles_op', 'wp_role_has_cap', 'editor', {'edit_posts': True, 'manage_options': False}, 'manage_options', counts=['role_has_cap@99'])
    call('roles_op', 'wp_role_has_cap', 'editor', {'edit_posts': True}, 'missing', counts=['role_has_cap@99'])
    call('roles_op', 'wp_roles_info', None, 'editor')
    call('roles_op', 'wp_roles_info', 1, 'administrator')
    call('roles_op', 'wp_roles_info', 1, 'nonexistent')
    call('roles_op', 'wp_roles_reinit')
    call('roles_op', 'get_role', 'author')
    call('roles_op', 'get_role', 'nonexistent')
    call('roles_op', 'current_user_can_for_site', 1, 1, 'manage_options')
    call('roles_op', 'current_user_can_for_site', 0, 1, 'manage_options')
    call('roles_op', 'user_can_for_site', 1, 1, 'manage_options')
    call('roles_op', 'user_can_for_site', 1, 0, 'manage_options')
    call('roles_op', 'user_can_for_site', 1, 'bad', 'manage_options')
    call('roles_op', 'get_super_admins')
    call('roles_op', 'grant_super_admin', 1)
    call('roles_op', 'revoke_super_admin', 1)
    return out


def run_users(suite, native, root, local, binary, config, selected):
    if selected is not None and selected != suite:
        return []
    rng = random.Random(SEED)
    setup = user_setup(rng)
    import re
    payload = {'setup': [re.sub(r'@@CAPS:(\w+)@@', lambda m: 'a:1:{s:%d:\\"%s\\";b:1;}' % (len(m.group(1)), m.group(1)), q) for q in setup],
               'setup_rust': [re.sub(r'@@CAPS:(\w+)@@', lambda m: '{\\"%s\\":true}' % m.group(1), q) for q in setup],
               'calls': user_calls(rng)}
    return run(suite, native, root, local, binary, config, selected, None, payload=payload)


def cases(native, root, local, binary, config, selected, fetch=None):
    return run_users('post-api:users', native, root, local, binary, config, selected) + \
        run_queries('post-api:query-tags', native, root, local, binary, config, selected) + \
        run_loop('post-api:loop', native, root, local, binary, config, selected) + \
        run('post-api:reads', native, root, local, binary, config, selected, False) + \
        run('post-api:writes', native, root, local, binary, config, selected, True)


SITE = {'pre_option_home': 'http://site.test', 'pre_option_siteurl': 'http://site.test'}
LOOP_VARS = [{'post_type': 'post', 'posts_per_page': 5}, {'post_type': 'page', 'posts_per_page': -1},
             {'p': B + 20}, {'p': B + 21, 'page': 2}, {'post_type': 'any', 'post_status': 'any', 'posts_per_page': 3, 'orderby': 'ID'},
             {'page_id': B + 1}, {'page_id': B + 2}, {'page_id': B + 4}, {'name': 'post-22'}, {'post_type': 'post', 'posts_per_page': 2, 'paged': 2},
             {'s': 'alpha', 'post_type': 'post'}, {'post_type': 'nope'}, {'feed': 'rss2', 'post_type': 'post', 'posts_per_page': 2},
             {'post_type': 'post', 'posts_per_page': 1, 'post_status': 'any', 'author': 2}, {'p': B + 99999}]


def loop_cases(rng, setup_info):
    out = []
    ids = [i['id'] for i in setup_info if i['type'] == 'post'][:6]
    for vars_ in LOOP_VARS:
        calls = [{'fn': 'in_the_loop', 'args': []}]
        for _ in range(8):
            calls += [{'fn': 'have_posts', 'args': []}, {'fn': 'the_post', 'args': []}, {'fn': 'in_the_loop', 'args': []}]
            calls += [{'fn': 'get_the_ID', 'args': []}, {'fn': 'has_excerpt', 'args': []}, {'fn': 'get_post_parent', 'args': []},
                      {'fn': 'has_post_parent', 'args': []}, {'fn': 'get_page_template_slug', 'args': []}, {'fn': 'post_custom', 'args': ['color']},
                      {'fn': 'post_custom', 'args': ['nope']}, {'fn': 'post_custom', 'args': ['_wp_old_slug']}]
        for a in (B + 20, B + 2, B + 6, B + 9, B + 60, 0, 999999, str(B + 4)):
            calls += [{'fn': 'has_excerpt', 'args': [a]}, {'fn': 'get_post_parent', 'args': [a]}, {'fn': 'has_post_parent', 'args': [a]},
                      {'fn': 'get_page_template_slug', 'args': [a]}]
        for tpl in ('', 'default', 'tpl/wide.php', ['default'], ['tpl/wide.php', 'x.php'], ['x.php'], 'x.php'):
            calls.append({'fn': 'is_page_template', 'args': [tpl]})
        calls += [{'fn': 'have_posts', 'args': []}, {'fn': 'in_the_loop', 'args': []}, {'fn': 'rewind_posts', 'args': []},
                  {'fn': 'next_post', 'args': []}, {'fn': 'wp_reset_postdata', 'args': []}, {'fn': 'the_post', 'args': []},
                  {'fn': 'wp_reset_postdata', 'args': []}, {'fn': 'wp_reset_query', 'args': []}]
        for pid in ids + [999999]:
            calls += [{'fn': 'generate_postdata', 'args': [B + pid if pid < B else pid]},
                      {'fn': 'setup_postdata', 'args': [B + pid if pid < B else pid]}]
        out.append({'vars': vars_, 'main': True, 'snapshot': True, 'calls': calls})
    for vars_ in LOOP_VARS[:8]:
        calls = [{'fn': 'query_posts', 'args': [vars_]}, {'fn': 'is_main_query', 'args': []}, {'fn': 'in_the_loop', 'args': []}]
        for _ in range(4):
            calls += [{'fn': 'have_posts', 'args': []}, {'fn': 'the_post', 'args': []}, {'fn': 'in_the_loop', 'args': []}]
        calls += [{'fn': 'is_single', 'args': []}, {'fn': 'is_home', 'args': []}, {'fn': 'is_page', 'args': []}]
        out.append({'vars': {'post_type': 'page', 'posts_per_page': 2}, 'main': True, 'snapshot': True, 'calls': calls})
    old = []
    for name in ('old-a', 'old-b', 'post-21', 'nope', ''):
        for extra in ({}, {'year': 2020}, {'year': 2021, 'monthnum': 2}, {'year': 2021, 'monthnum': 1, 'day': 5}, {'monthnum': 2}, {'day': 9}):
            vars_ = dict(extra, name=name)
            old.append({'vars': dict(vars_, **({'post_type': 'post'} if rng.random() < .3 else {})), 'main': True, 'snapshot': False, 'force_404': True, 'filters': SITE,
                        'calls': [{'fn': 'wp_old_slug_redirect', 'args': []}]})
            old.append({'vars': dict(vars_, paged=2), 'main': True, 'snapshot': False, 'force_404': True, 'filters': SITE, 'calls': [{'fn': 'wp_old_slug_redirect', 'args': []}]})
            old.append({'vars': vars_, 'main': True, 'snapshot': False,
                        'calls': [{'fn': f, 'args': [t]} for f in ('_find_post_by_old_slug', '_find_post_by_old_date') for t in ('post', 'page', 'attachment', 'book')]})
    out.extend(old)
    return out


def run_loop(suite, native, root, local, binary, config, selected):
    if selected is not None and selected != suite:
        return []
    rng = random.Random(SEED)
    setup, info = dataset(rng, templates=True)
    return run_queries(suite, native, root, local, binary, config, selected, payload={'setup': setup, 'queries': loop_cases(rng, info)})


def run_queries(suite, native, root, local, binary, config, selected, payload=None):
    if selected is not None and selected != suite:
        return []
    rng = random.Random(SEED)
    payload = payload or {'queries': query_cases(rng)}
    inputs = local / f'post-api-q-{os.getpid()}.json'
    inputs.write_text(json.dumps(payload))
    try:
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/post-api-check.php'), str(inputs)))
        result = subprocess.run([str(binary), 'post-api-check', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=600)
    finally:
        inputs.unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError('post-api-check failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = []
    for case, want, got in zip(payload['queries'], expected, actual):
        for call, a, b in zip(case['calls'], want, got):
            if mask(a) != mask(b):
                differences.append({'call': {'fn': call['fn'], 'args': call['args'], 'vars': case['vars'], 'main': case['main']},
                                    'reference': {'value': a}, 'wprs': {'value': b}})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    calls = sum(len(c['calls']) for c in payload['queries'])
    return [{'id': suite, 'kind': 'post-api', 'passed': not differences, 'programs': calls,
             'nonempty_reference': sum(1 for w in expected for x in w if x not in (False, None, '', 0)),
             'differences': differences[:int(os.environ.get('WPRS_DIFF_LIMIT', 40))]}]


def run(suite, native, root, local, binary, config, selected, writes, payload=None):
    if selected is not None and selected != suite:
        return []
    rng = random.Random(SEED)
    if payload is not None:
        pass
    elif writes:
        setup, info = write_setup(rng)
        payload = {'setup': setup, 'calls': write_calls(rng, info), 'writes': True}
    else:
        setup, info = dataset(rng)
        setup.extend([
            f"INSERT INTO {{prefix}}postmeta (post_id,meta_key,meta_value) VALUES ({B + 20},'_thumbnail_id','{B + 60}'),({B + 60},'_wp_attached_file','2024/01/thumb.jpg')",
            "CREATE TEMPORARY TABLE {prefix}site (id bigint(20) NOT NULL AUTO_INCREMENT, domain varchar(200) NOT NULL default '', path varchar(100) NOT NULL default '', PRIMARY KEY (id))",
            "INSERT INTO {prefix}site (id, domain, path) VALUES (1,'example.org','/'),(2,'alpha.test','/blog/'),(3,'beta.test','/sub/')",
            "CREATE TEMPORARY TABLE {prefix}blogs (blog_id bigint(20) NOT NULL AUTO_INCREMENT, site_id bigint(20) NOT NULL default '0', domain varchar(200) NOT NULL default '', path varchar(100) NOT NULL default '', registered datetime NOT NULL default '0000-00-00 00:00:00', last_updated datetime NOT NULL default '0000-00-00 00:00:00', public tinyint(2) NOT NULL default '1', archived tinyint(2) NOT NULL default '0', mature tinyint(2) NOT NULL default '0', spam tinyint(2) NOT NULL default '0', deleted tinyint(2) NOT NULL default '0', lang_id int(11) NOT NULL default '0', PRIMARY KEY (blog_id))",
            "INSERT INTO {prefix}blogs (blog_id, site_id, domain, path, registered, last_updated, public, archived, mature, spam, deleted, lang_id) VALUES (1,1,'example.org','/','2022-01-01 00:00:00','2023-01-01 00:00:00',1,0,0,0,0,1),(2,1,'alpha.test','/blog/','2023-01-01 00:00:00','2023-06-01 00:00:00',1,1,0,0,0,2),(3,2,'beta.test','/sub/','2024-01-01 00:00:00','2024-06-01 00:00:00',0,0,0,0,0,0)",
            "CREATE TEMPORARY TABLE {prefix}blogmeta (meta_id bigint(20) unsigned NOT NULL AUTO_INCREMENT, blog_id bigint(20) NOT NULL default '0', meta_key varchar(255) default NULL, meta_value longtext, PRIMARY KEY (meta_id))",
            "INSERT INTO {prefix}blogmeta (blog_id, meta_key, meta_value) VALUES (1,'tier','free'),(2,'tier','pro'),(3,'tier','pro')",
        ])
        payload = {'setup': setup, 'calls': calls(rng)}
    inputs = local / f'post-api-{os.getpid()}.json'
    inputs.write_text(json.dumps(payload))
    try:
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/post-api-check.php'), str(inputs)))
        result = subprocess.run([str(binary), 'post-api-check', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=600)
    finally:
        inputs.unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError('post-api-check failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = []
    for call, want, got in zip(payload['calls'], expected, actual):
        if call['fn'] in ('password_reset_roundtrip', 'wp_generate_user_request_key'):
            # The random key's hash differs by design: compare the outcome only.
            want, got = {'value': want.get('value')}, {'value': got.get('value')}
        if mask(want) != mask(got):
            differences.append({'call': call, 'reference': want, 'wprs': got})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    return [{'id': suite, 'kind': 'post-api', 'passed': not differences, 'programs': len(payload['calls']),
             'nonempty_reference': sum(1 for w in expected if w.get('value') not in (None, {'array': []}, False)),
             'differences': differences[:int(os.environ.get('WPRS_DIFF_LIMIT', 40))]}]
