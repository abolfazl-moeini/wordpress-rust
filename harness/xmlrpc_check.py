"""xmlrpc.php: PHP-vs-Rust responses (and full database state for write methods)
over real XML-RPC POST requests.

Read-only programs run against the transferred fixture snapshot directly.
Mutating programs save and restore a per-program checkpoint and compare both
the XML-RPC response and the full database state afterwards.
All mutation is restricted to the named disposable fixture databases.
"""
import json
import os
import secrets
import shutil
import subprocess
import threading
import time
import xmlrpc.client

import fixed_clock
import instance
from compare import differences, normalized

SUITE = 'xmlrpc:core'


def call_xml(method, *params):
    return xmlrpc.client.dumps(params, methodname=method, allow_none=False).encode('utf-8')


def programs(data):
    pw = data['password']
    u = data['users']
    admin = u['administrator']['login']
    admin_email = u['administrator']['email']
    admin_id = u['administrator']['id']
    editor = u['editor']['login']
    editor_id = u['editor']['id']
    author = u['author']['login']
    contributor = u['contributor']['login']
    sub = u['subscriber']['login']
    sub_id = u['subscriber']['id']
    t = data['terms']
    cat_id = t['cat_id']
    child_cat_id = t['child_cat_id']
    tag_id = t['tag_id']
    meta_id = t['meta_id']
    delete_meta_id = t['delete_meta_id']

    # (name, raw_xml_bytes, mutates, options_override)
    return [
        # Protocol & IXR_Server errors
        ('empty-body', b'', False, {}),
        ('malformed-xml', b'<methodCall><methodName>demo.sayHello</methodCall>', False, {}),
        ('non-methodcall', b'<?xml version="1.0"?><methodResponse><params></params></methodResponse>', False, {}),
        ('unknown-method', call_xml('no.such.method'), False, {}),

        # IXR_Server system.* callbacks
        ('system-getCapabilities', call_xml('system.getCapabilities'), False, {}),
        ('system-listMethods', call_xml('system.listMethods'), False, {}),
        ('system-multicall-basic', call_xml('system.multicall', [
            {'methodName': 'demo.sayHello', 'params': []},
            {'methodName': 'demo.addTwoNumbers', 'params': [10, 32]},
            {'methodName': 'no.such.method', 'params': []},
        ]), False, {}),
        ('system-multicall-recursive', call_xml('system.multicall', [
            {'methodName': 'system.multicall', 'params': []},
        ]), False, {}),
        ('system-multicall-auth-lockout', call_xml('system.multicall', [
            {'methodName': 'wp.getUsersBlogs', 'params': [admin, 'wrong-password']},
            {'methodName': 'wp.getUsersBlogs', 'params': [admin, pw]},
        ]), False, {}),

        # Demo & MovableType discovery
        ('demo-sayHello', call_xml('demo.sayHello'), False, {}),
        ('demo-addTwoNumbers-ok', call_xml('demo.addTwoNumbers', 17, 25), False, {}),
        ('demo-addTwoNumbers-negative', call_xml('demo.addTwoNumbers', -5, 3), False, {}),
        ('demo-addTwoNumbers-bad-count', call_xml('demo.addTwoNumbers', 5), False, {}),
        ('demo-addTwoNumbers-bad-type', call_xml('demo.addTwoNumbers', '1', 2), False, {}),
        ('mt-supportedMethods', call_xml('mt.supportedMethods'), False, {}),
        ('mt-supportedTextFilters', call_xml('mt.supportedTextFilters'), False, {}),

        # Authentication & getUsersBlogs
        ('wp-getUsersBlogs-admin', call_xml('wp.getUsersBlogs', admin, pw), False, {}),
        ('wp-getUsersBlogs-email-login', call_xml('wp.getUsersBlogs', admin_email, pw), False, {}),
        ('wp-getUsersBlogs-subscriber', call_xml('wp.getUsersBlogs', sub, pw), False, {}),
        ('wp-getUsersBlogs-bad-pass', call_xml('wp.getUsersBlogs', admin, 'wrong'), False, {}),
        ('wp-getUsersBlogs-insufficient-args', call_xml('wp.getUsersBlogs', admin), False, {}),
        ('blogger-getUsersBlogs-admin', call_xml('blogger.getUsersBlogs', 'appkey', admin, pw), False, {}),
        ('blogger-getUsersBlogs-bad-args', call_xml('blogger.getUsersBlogs', 'appkey', admin), False, {}),
        ('metaWeblog-getUsersBlogs-admin', call_xml('metaWeblog.getUsersBlogs', 'appkey', admin, pw), False, {}),

        # Site options
        ('wp-getOptions-all-admin', call_xml('wp.getOptions', 1, admin, pw), False, {}),
        ('wp-getOptions-all-subscriber', call_xml('wp.getOptions', 1, sub, pw), False, {}),
        ('wp-getOptions-subset', call_xml('wp.getOptions', 1, admin, pw, ['software_name', 'blog_title', 'nonexistent_opt', 'post_thumbnail']), False, {}),
        ('wp-setOptions-denied-subscriber', call_xml('wp.setOptions', 1, sub, pw, {'blog_title': 'Nope'}), False, {}),
        ('wp-setOptions-update', call_xml('wp.setOptions', 1, admin, pw, {
            'blog_title': 'XML-RPC Updated Title',
            'blog_tagline': 'Updated via XML-RPC',
            'date_format': 'Y-m-d',
            'thumbnail_size_w': '200',
            'software_name': 'IgnoredReadonly',
            'nonexistent_opt': 'IgnoredUnknown',
        }), True, {}),

        # Status lists, post formats, page templates
        ('wp-getPostStatusList-admin', call_xml('wp.getPostStatusList', 1, admin, pw), False, {}),
        ('wp-getPostStatusList-subscriber', call_xml('wp.getPostStatusList', 1, sub, pw), False, {}),
        ('wp-getPageStatusList-admin', call_xml('wp.getPageStatusList', 1, admin, pw), False, {}),
        ('wp-getPageStatusList-author', call_xml('wp.getPageStatusList', 1, author, pw), False, {}),
        ('wp-getCommentStatusList-admin', call_xml('wp.getCommentStatusList', 1, admin, pw), False, {}),
        ('wp-getCommentStatusList-contributor', call_xml('wp.getCommentStatusList', 1, contributor, pw), False, {}),
        ('wp-getPostFormats-default', call_xml('wp.getPostFormats', 1, admin, pw), False, {}),
        ('wp-getPostFormats-show-supported', call_xml('wp.getPostFormats', 1, admin, pw, {'show-supported': True}), False, {}),
        ('wp-getPostFormats-subscriber', call_xml('wp.getPostFormats', 1, sub, pw), False, {}),
        ('wp-getPageTemplates-admin', call_xml('wp.getPageTemplates', 1, admin, pw), False, {}),
        ('wp-getPageTemplates-author', call_xml('wp.getPageTemplates', 1, author, pw), False, {}),

        # Post types & taxonomies
        ('wp-getPostType-post', call_xml('wp.getPostType', 1, admin, pw, 'post'), False, {}),
        ('wp-getPostType-page-all-fields', call_xml('wp.getPostType', 1, admin, pw, 'page', ['labels', 'cap', 'menu', 'taxonomies']), False, {}),
        ('wp-getPostType-attachment-menu', call_xml('wp.getPostType', 1, admin, pw, 'attachment', ['menu']), False, {}),
        ('wp-getPostType-invalid', call_xml('wp.getPostType', 1, admin, pw, 'no_such_type'), False, {}),
        ('wp-getPostType-denied-subscriber', call_xml('wp.getPostType', 1, sub, pw, 'post'), False, {}),
        ('wp-getPostType-insufficient-args', call_xml('wp.getPostType', 1, admin, pw), False, {}),
        ('wp-getPostTypes-default', call_xml('wp.getPostTypes', 1, admin, pw), False, {}),
        ('wp-getPostTypes-all-admin', call_xml('wp.getPostTypes', 1, admin, pw, {}, ['menu', 'taxonomies']), False, {}),
        ('wp-getPostTypes-hierarchical', call_xml('wp.getPostTypes', 1, admin, pw, {'hierarchical': True}), False, {}),
        ('wp-getTaxonomy-category', call_xml('wp.getTaxonomy', 1, admin, pw, 'category'), False, {}),
        ('wp-getTaxonomy-post-tag-all-fields', call_xml('wp.getTaxonomy', 1, admin, pw, 'post_tag', ['labels', 'cap', 'menu', 'object_type']), False, {}),
        ('wp-getTaxonomy-invalid', call_xml('wp.getTaxonomy', 1, admin, pw, 'no_such_tax'), False, {}),
        ('wp-getTaxonomy-denied-subscriber', call_xml('wp.getTaxonomy', 1, sub, pw, 'category'), False, {}),
        ('wp-getTaxonomies-default', call_xml('wp.getTaxonomies', 1, admin, pw), False, {}),
        ('wp-getTaxonomies-all-admin', call_xml('wp.getTaxonomies', 1, admin, pw, {}, ['labels', 'cap', 'menu', 'object_type']), False, {}),

        # Users & profiles (Slice 2)
        ('wp-getUser-admin', call_xml('wp.getUser', 1, admin, pw, editor_id), False, {}),
        ('wp-getUser-basic-fields', call_xml('wp.getUser', 1, admin, pw, editor_id, ['basic']), False, {}),
        ('wp-getUser-subset-fields', call_xml('wp.getUser', 1, admin, pw, editor_id, ['username', 'roles']), False, {}),
        ('wp-getUser-invalid-id', call_xml('wp.getUser', 1, admin, pw, 999999), False, {}),
        ('wp-getUser-denied-subscriber', call_xml('wp.getUser', 1, sub, pw, admin_id), False, {}),
        ('wp-getUser-self-subscriber', call_xml('wp.getUser', 1, sub, pw, sub_id), False, {}),
        ('wp-getUsers-admin-all', call_xml('wp.getUsers', 1, admin, pw), False, {}),
        ('wp-getUsers-filter-role', call_xml('wp.getUsers', 1, admin, pw, {'role': 'editor'}), False, {}),
        ('wp-getUsers-invalid-role', call_xml('wp.getUsers', 1, admin, pw, {'role': 'no_such_role'}), False, {}),
        ('wp-getUsers-who-authors-paged', call_xml('wp.getUsers', 1, admin, pw, {
            'who': 'authors',
            'number': 2,
            'offset': 1,
            'orderby': 'ID',
            'order': 'DESC',
        }, ['basic', 'roles']), False, {}),
        ('wp-getUsers-denied-editor', call_xml('wp.getUsers', 1, editor, pw), False, {}),
        ('wp-getProfile-admin', call_xml('wp.getProfile', 1, admin, pw), False, {}),
        ('wp-getProfile-subscriber-subset', call_xml('wp.getProfile', 1, sub, pw, ['basic', 'first_name']), False, {}),
        ('wp-editProfile-update', call_xml('wp.editProfile', 1, editor, pw, {
            'first_name': 'UpdatedFirst',
            'last_name': 'UpdatedLast',
            'url': 'https://example.org/updated-editor',
            'display_name': 'Updated Editor Display',
            'nickname': 'UpdatedNick',
            'nicename': 'updated-editor-slug',
            'bio': 'Updated bio via XML-RPC.',
        }), True, {}),
        ('wp-getAuthors-admin', call_xml('wp.getAuthors', 1, admin, pw), False, {}),
        ('wp-getAuthors-denied-subscriber', call_xml('wp.getAuthors', 1, sub, pw), False, {}),
        ('blogger-getUserInfo-editor', call_xml('blogger.getUserInfo', 'appkey', editor, pw), False, {}),
        ('blogger-getUserInfo-denied-subscriber', call_xml('blogger.getUserInfo', 'appkey', sub, pw), False, {}),

        # Terms, tags & categories (Slice 2)
        ('wp-getTerm-category', call_xml('wp.getTerm', 1, admin, pw, 'category', cat_id), False, {}),
        ('wp-getTerm-tag', call_xml('wp.getTerm', 1, admin, pw, 'post_tag', tag_id), False, {}),
        ('wp-getTerm-invalid-taxonomy', call_xml('wp.getTerm', 1, admin, pw, 'no_such_tax', cat_id), False, {}),
        ('wp-getTerm-invalid-id', call_xml('wp.getTerm', 1, admin, pw, 'category', 999999), False, {}),
        ('wp-getTerm-denied-subscriber', call_xml('wp.getTerm', 1, sub, pw, 'category', cat_id), False, {}),
        ('wp-getTerms-categories-all', call_xml('wp.getTerms', 1, admin, pw, 'category'), False, {}),
        ('wp-getTerms-filtered', call_xml('wp.getTerms', 1, admin, pw, 'category', {
            'number': 2,
            'offset': 0,
            'orderby': 'term_id',
            'order': 'DESC',
            'hide_empty': False,
            'search': 'XML-RPC',
        }), False, {}),
        ('wp-getTerms-invalid-taxonomy', call_xml('wp.getTerms', 1, admin, pw, 'no_such_tax'), False, {}),
        ('wp-getTerms-denied-subscriber', call_xml('wp.getTerms', 1, sub, pw, 'category'), False, {}),
        ('wp-newTerm-category-with-meta', call_xml('wp.newTerm', 1, admin, pw, {
            'taxonomy': 'category',
            'name': 'XML-RPC Created Term',
            'slug': 'xmlrpc-created-term',
            'description': 'Created via wp.newTerm',
            'parent': cat_id,
            'custom_fields': [
                {'key': 'xmlrpc_new_meta', 'value': 'hello-term-meta'},
            ],
        }), True, {}),
        ('wp-newTerm-nonhierarchical-parent', call_xml('wp.newTerm', 1, admin, pw, {
            'taxonomy': 'post_tag',
            'name': 'Bad Tag Parent',
            'parent': tag_id,
        }), False, {}),
        ('wp-newTerm-empty-name', call_xml('wp.newTerm', 1, admin, pw, {
            'taxonomy': 'category',
            'name': '   ',
        }), False, {}),
        ('wp-newTerm-missing-parent', call_xml('wp.newTerm', 1, admin, pw, {
            'taxonomy': 'category',
            'name': 'Orphan Cat',
            'parent': 999999,
        }), False, {}),
        ('wp-newTerm-denied-author', call_xml('wp.newTerm', 1, author, pw, {
            'taxonomy': 'category',
            'name': 'Denied Cat',
        }), False, {}),
        ('wp-editTerm-category-and-meta', call_xml('wp.editTerm', 1, admin, pw, cat_id, {
            'taxonomy': 'category',
            'name': 'XML-RPC Renamed Cat',
            'slug': 'xmlrpc-renamed-cat',
            'description': 'Updated via wp.editTerm',
            'custom_fields': [
                {'id': meta_id, 'key': 'xmlrpc_meta_key', 'value': 'updated_value'},
                {'id': delete_meta_id},
                {'key': 'xmlrpc_added_on_edit', 'value': 'added_value'},
            ],
        }), True, {}),
        ('wp-editTerm-invalid-id', call_xml('wp.editTerm', 1, admin, pw, 999999, {
            'taxonomy': 'category',
            'name': 'Nope',
        }), False, {}),
        ('wp-editTerm-denied-author', call_xml('wp.editTerm', 1, author, pw, cat_id, {
            'taxonomy': 'category',
            'name': 'Denied Rename',
        }), False, {}),
        ('wp-deleteTerm-category', call_xml('wp.deleteTerm', 1, admin, pw, 'category', child_cat_id), True, {}),
        ('wp-deleteTerm-default-category', call_xml('wp.deleteTerm', 1, admin, pw, 'category', 1), False, {}),
        ('wp-deleteTerm-invalid-id', call_xml('wp.deleteTerm', 1, admin, pw, 'category', 999999), False, {}),
        ('wp-getTags-admin', call_xml('wp.getTags', 1, admin, pw), False, {}),
        ('wp-getTags-denied-subscriber', call_xml('wp.getTags', 1, sub, pw), False, {}),
        ('wp-newCategory-create', call_xml('wp.newCategory', 1, admin, pw, {
            'name': 'XML-RPC Legacy Cat',
            'slug': 'xmlrpc-legacy-cat',
            'parent_id': cat_id,
            'description': 'Created via wp.newCategory',
        }), True, {}),
        ('wp-newCategory-duplicate', call_xml('wp.newCategory', 1, admin, pw, {
            'name': 'XML-RPC Fixture Cat',
        }), False, {}),
        ('wp-newCategory-denied-author', call_xml('wp.newCategory', 1, author, pw, {
            'name': 'Denied Legacy Cat',
        }), False, {}),
        ('wp-deleteCategory-ok', call_xml('wp.deleteCategory', 1, admin, pw, child_cat_id), True, {}),
        ('wp-deleteCategory-denied-author', call_xml('wp.deleteCategory', 1, author, pw, child_cat_id), False, {}),
        ('wp-suggestCategories-match', call_xml('wp.suggestCategories', 1, admin, pw, 'XML-RPC', 5), False, {}),
        ('wp-suggestCategories-denied-subscriber', call_xml('wp.suggestCategories', 1, sub, pw, 'XML-RPC', 5), False, {}),
        ('wp-getCategories-admin', call_xml('wp.getCategories', 1, admin, pw), False, {}),
        ('metaWeblog-getCategories-admin', call_xml('metaWeblog.getCategories', 1, admin, pw), False, {}),
        ('metaWeblog-getCategories-denied-subscriber', call_xml('metaWeblog.getCategories', 1, sub, pw), False, {}),
        ('mt-getCategoryList-admin', call_xml('mt.getCategoryList', 1, admin, pw), False, {}),
        ('mt-getCategoryList-denied-subscriber', call_xml('mt.getCategoryList', 1, sub, pw), False, {}),
    ]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'xmlrpc-fixture-checkpoint.json'
    program_checkpoint = local / 'xmlrpc-program-checkpoint.json'
    setup_state = local / 'xmlrpc-setup-checkpoint.json'
    payload = local / 'xmlrpc-private.json'
    state = local / 'xmlrpc-state-check.json'
    php = root / 'harness/php/xmlrpc-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    snapshot_php = root / 'harness/php/snapshot.php'
    base = f'http://127.0.0.1:{port}'
    current = ['setup']

    def chain(*steps):
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode):
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('XML-RPC fixture transfer differs (' + current[0] + ')')
        return result

    def snapshot(mode):
        native.wp('eval-file', str(snapshot_php), mode, str(state))
        return checked(mode)

    def prepare_program_checkpoint():
        program_checkpoint.unlink(missing_ok=True)
        fd = os.open(program_checkpoint, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
            shutil.copyfileobj(source, output)

    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    rows = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'password': 'Xmlrpc!' + secrets.token_hex(8)}, output)
        chain([php, 'setup', payload], [snapshot_php, 'transfer', state])
        checked('transfer')
        data = json.loads(payload.read_text())
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))

        with (local / 'xmlrpc-server.log').open('w') as log:
            server = subprocess.Popen(
                [str(binary), 'serve', '--config', str(config), '--root', str(root),
                 '--listen', f'127.0.0.1:{port}'],
                cwd=root, stdout=log, stderr=log,
                env={**os.environ, **fixed_clock.env()},
            )
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('XML-RPC target exited; inspect xmlrpc-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('XML-RPC target did not become ready')

            for name, body, mutates, options in programs(data):
                current[0] = name
                if mutates or options:
                    prepare_program_checkpoint()
                    try:
                        if options:
                            data['case'] = {'options': options}
                            payload.write_text(json.dumps(data))
                            chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                            checked('transfer')
                        errors = run_request(body, fetch, base)
                        if mutates:
                            chain(
                                [snapshot_php, 'compare', state],
                                [checkpoint_php, 'restore', program_checkpoint],
                            )
                            after = checked('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                            snapshot('transfer')
                        else:
                            chain(
                                [checkpoint_php, 'restore', program_checkpoint],
                                [snapshot_php, 'transfer', state],
                            )
                            checked('transfer')
                    finally:
                        if program_checkpoint.exists():
                            native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                            snapshot('transfer')
                else:
                    errors = run_request(body, fetch, base)
                rows.append({'id': name, 'passed': not errors, 'errors': errors})
    finally:
        if server is not None:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
        try:
            native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
            current[0] = 'restore'
            snapshot('transfer')
        finally:
            payload.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
            setup_state.unlink(missing_ok=True)

    return [{'id': SUITE, 'kind': 'xmlrpc', 'passed': all(row['passed'] for row in rows),
             'programs': len(rows), 'differences': [row for row in rows if not row['passed']]}]


def run_request(body, fetch, base):
    origins = {'reference': instance.reference_base(), 'wprs': base}
    headers = {'Content-Type': 'text/xml'}
    responses = {}
    fixed_clock.step()

    def send(side):
        responses[side] = fetch(origins[side], '/xmlrpc.php', dict(headers), 'POST', body)

    threads = [threading.Thread(target=send, args=(side,)) for side in origins]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    for side in origins:
        if side not in responses:
            raise RuntimeError('XML-RPC request failed')
    return [d for d in differences(normalized(responses['reference']), normalized(responses['wprs']))]


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
