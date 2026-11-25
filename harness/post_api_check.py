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


def dataset(rng):
    def stamp(lo=2018, hi=2026):
        return '%04d-%02d-%02d %02d:%02d:%02d' % (rng.randint(lo, hi), rng.randint(1, 12), rng.randint(1, 28),
                                                rng.randint(0, 23), rng.randint(0, 59), rng.randint(0, 59))

    rows = []

    def add(pid, title, name, status='publish', ptype='post', parent=0, mime='', author=1, order=0, content='',
            excerpt='', comment_count=0):
        date = stamp()
        mod = stamp(2024, 2026)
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
            order=rng.randint(0, 3), content=rng.choice(['hello world', 'lorem ipsum dolor', 'the quick fox', '']),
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
    setup = []
    for table in ('posts', 'postmeta'):
        setup.append(f'CREATE TEMPORARY TABLE {{prefix}}api_probe_{table} LIKE {{prefix}}{table}')
        setup.append(f'ALTER TABLE {{prefix}}api_probe_{table} RENAME TO {{prefix}}{table}')
    setup.append('INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,'
                 'post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,'
                 'post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,'
                 'comment_count) VALUES ' + ','.join(rows))
    setup.append('INSERT INTO {prefix}postmeta (post_id,meta_key,meta_value) VALUES ' + ','.join(meta))
    return setup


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
    return out


def cases(native, root, local, binary, config, selected, fetch=None):
    suite = 'post-api:reads'
    if selected is not None and selected != suite:
        return []
    rng = random.Random(SEED)
    payload = {'setup': dataset(rng), 'calls': calls(rng)}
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
        if want != got:
            differences.append({'call': call, 'reference': want, 'wprs': got})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    return [{'id': suite, 'kind': 'post-api', 'passed': not differences, 'programs': len(payload['calls']),
             'nonempty_reference': sum(1 for w in expected if w.get('value') not in (None, {'array': []}, False)),
             'differences': differences[:int(os.environ.get('WPRS_DIFF_LIMIT', 40))]}]
