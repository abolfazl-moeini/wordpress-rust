"""xmlrpc.php: PHP-vs-Rust responses (and full database state for write methods)
over real XML-RPC POST requests.

Read-only programs run against the transferred fixture snapshot directly.
Mutating programs save and restore a per-program checkpoint and compare both
the XML-RPC response and the full database state afterwards.
All mutation is restricted to the named disposable fixture databases.
"""
import base64
import json
import os
import secrets
import shutil
import subprocess
import threading
import time
import urllib.parse
import xmlrpc.client
from pathlib import Path

import fixed_clock
import instance
from compare import differences, normalized

SUITE = 'xmlrpc:core'

# Valid 1x1 red PNG for XML-RPC image upload parity tests.
TINY_PNG = base64.b64decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='
)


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
    p = data['posts']
    post_id = p['post_id']
    draft_post_id = p['draft_post_id']
    oldest_rev_id = p['oldest_rev_id']
    post_meta_id = p['post_meta_id']
    post_delete_meta_id = p['post_delete_meta_id']
    closed_post_id = p['closed_post_id']
    password_post_id = p['password_post_id']
    private_post_id = p['private_post_id']
    parent_page_id = p['parent_page_id']
    child_page_id = p['child_page_id']
    c = data['comments']
    approved_comment_id = c['approved_id']
    hold_comment_id = c['hold_id']
    spam_comment_id = c['spam_id']
    m = data['media']
    unattached_att_id = m['unattached_id']
    attached_att_id = m['attached_id']
    pb = data['pingback']
    pb_target_url = pb['target_url']
    pb_source_url = pb['source_url']
    pb_nolink_url = pb['nolink_url']
    pb_closed_url = pb['closed_url']
    pb_existing_url = pb['existing_url']
    home = data['home']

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

        # Posts, pages & revisions (Slice 3)
        ('wp-getPost-default', call_xml('wp.getPost', 1, admin, pw, post_id), False, {}),
        ('wp-getPost-subset-enclosure', call_xml('wp.getPost', 1, admin, pw, post_id, ['post_title', 'post_status', 'enclosure']), False, {}),
        ('wp-getPost-invalid-id', call_xml('wp.getPost', 1, admin, pw, 999999), False, {}),
        ('wp-getPost-denied-subscriber', call_xml('wp.getPost', 1, sub, pw, post_id), False, {}),
        ('wp-getPost-insufficient-args', call_xml('wp.getPost', 1, admin, pw), False, {}),
        ('wp-getPosts-default', call_xml('wp.getPosts', 1, admin, pw), False, {}),
        ('wp-getPosts-filtered', call_xml('wp.getPosts', 1, admin, pw, {
            'post_type': 'post',
            'post_status': 'publish',
            'number': 2,
            'offset': 0,
            'orderby': 'ID',
            'order': 'DESC',
            's': 'XML-RPC Fixture',
        }, ['post_title', 'post_status', 'terms']), False, {}),
        ('wp-getPosts-invalid-type', call_xml('wp.getPosts', 1, admin, pw, {'post_type': 'no_such_type'}), False, {}),
        ('wp-getPosts-denied-subscriber', call_xml('wp.getPosts', 1, sub, pw), False, {}),
        ('wp-newPost-rich', call_xml('wp.newPost', 1, admin, pw, {
            'post_type': 'post',
            'post_status': 'publish',
            'post_title': 'XML-RPC Created Post',
            'post_content': 'Created via wp.newPost with https://example.org/uploads/xmlrpc-attach.txt.',
            'post_excerpt': 'Short XML-RPC excerpt.',
            'comment_status': 'open',
            'sticky': True,
            'post_format': 'aside',
            'terms': {'category': [cat_id]},
            'terms_names': {'post_tag': ['XML-RPC New Tag']},
            'custom_fields': [
                {'key': 'xmlrpc_created_cf', 'value': 'created_cf_val'},
            ],
            'enclosure': {
                'url': 'https://example.org/new.mp3',
                'length': 4096,
                'type': 'audio/mpeg',
            },
        }), True, {}),
        ('wp-newPost-with-date', call_xml('wp.newPost', 1, admin, pw, {
            'post_type': 'post',
            'post_status': 'draft',
            'post_title': 'XML-RPC Dated Draft',
            'post_content': 'Draft with explicit date.',
            'post_date': xmlrpc.client.DateTime('20250615T12:30:00'),
        }), True, {}),
        ('wp-newPost-ambiguous-term-name', call_xml('wp.newPost', 1, admin, pw, {
            'post_title': 'Ambiguous Term Post',
            'terms_names': {'category': ['XML-RPC Ambiguous']},
        }), True, {}),
        ('wp-newPost-internal-type-denied', call_xml('wp.newPost', 1, admin, pw, {
            'post_type': 'customize_changeset',
            'post_title': 'Denied Internal',
        }), False, {}),
        ('wp-newPost-invalid-type', call_xml('wp.newPost', 1, admin, pw, {
            'post_type': 'no_such_type',
            'post_title': 'Bad Type',
        }), False, {}),
        ('wp-newPost-sticky-private-denied', call_xml('wp.newPost', 1, admin, pw, {
            'post_status': 'private',
            'post_title': 'Private Sticky',
            'sticky': True,
        }), True, {}),
        ('wp-newPost-contributor-publish-denied', call_xml('wp.newPost', 1, contributor, pw, {
            'post_status': 'publish',
            'post_title': 'Denied Publish',
        }), False, {}),
        ('wp-newPost-denied-subscriber', call_xml('wp.newPost', 1, sub, pw, {
            'post_title': 'Subscriber Post',
        }), False, {}),
        ('wp-newPost-invalid-term-id', call_xml('wp.newPost', 1, admin, pw, {
            'post_title': 'Bad Term ID',
            'terms': {'category': [999999]},
        }), True, {}),
        ('wp-newPost-unsupported-taxonomy', call_xml('wp.newPost', 1, admin, pw, {
            'post_type': 'page',
            'post_title': 'Page With Cat',
            'terms': {'category': [cat_id]},
        }), True, {}),
        ('wp-editPost-update', call_xml('wp.editPost', 1, admin, pw, post_id, {
            'post_title': 'XML-RPC Edited Post Title',
            'post_content': 'Edited content via wp.editPost.',
            'sticky': True,
            'custom_fields': [
                {'id': post_meta_id, 'key': 'xmlrpc_post_key', 'value': 'post_updated_val'},
                {'id': post_delete_meta_id},
                {'key': 'xmlrpc_post_added_key', 'value': 'post_added_val'},
            ],
        }), True, {}),
        ('wp-editPost-if-not-modified-since-conflict', call_xml('wp.editPost', 1, admin, pw, post_id, {
            'post_title': 'Stale Edit',
            'if_not_modified_since': xmlrpc.client.DateTime('20000101T00:00:00Z'),
        }), False, {}),
        ('wp-editPost-change-type-denied', call_xml('wp.editPost', 1, admin, pw, post_id, {
            'post_type': 'page',
        }), False, {}),
        ('wp-editPost-invalid-id', call_xml('wp.editPost', 1, admin, pw, 999999, {
            'post_title': 'Missing',
        }), False, {}),
        ('wp-editPost-denied-author', call_xml('wp.editPost', 1, author, pw, post_id, {
            'post_title': 'Denied Edit',
        }), False, {}),
        ('wp-deletePost-ok', call_xml('wp.deletePost', 1, admin, pw, post_id), True, {}),
        ('wp-deleteFile-alias', call_xml('wp.deleteFile', 1, admin, pw, post_id), True, {}),
        ('wp-deletePost-invalid-id', call_xml('wp.deletePost', 1, admin, pw, 999999), False, {}),
        ('wp-deletePost-denied-subscriber', call_xml('wp.deletePost', 1, sub, pw, post_id), False, {}),

        # Pages
        ('wp-getPage-child', call_xml('wp.getPage', 1, child_page_id, admin, pw), False, {}),
        ('wp-getPage-not-a-page', call_xml('wp.getPage', 1, post_id, admin, pw), False, {}),
        ('wp-getPage-invalid-id', call_xml('wp.getPage', 1, 999999, admin, pw), False, {}),
        ('wp-getPage-denied-author', call_xml('wp.getPage', 1, child_page_id, author, pw), False, {}),
        ('wp-getPages-admin', call_xml('wp.getPages', 1, admin, pw), False, {}),
        ('wp-getPages-limit-1', call_xml('wp.getPages', 1, admin, pw, 1), False, {}),
        ('wp-getPages-denied-author', call_xml('wp.getPages', 1, author, pw), False, {}),
        ('wp-deletePage-ok', call_xml('wp.deletePage', 1, admin, pw, child_page_id), True, {}),
        ('wp-deletePage-not-a-page', call_xml('wp.deletePage', 1, admin, pw, post_id), False, {}),
        ('wp-deletePage-denied-author', call_xml('wp.deletePage', 1, author, pw, child_page_id), False, {}),
        ('wp-getPageList-admin', call_xml('wp.getPageList', 1, admin, pw), False, {}),
        ('wp-getPageList-denied-author', call_xml('wp.getPageList', 1, author, pw), False, {}),

        # Revisions
        ('wp-getRevisions-default', call_xml('wp.getRevisions', 1, admin, pw, post_id), False, {}),
        ('wp-getRevisions-fields', call_xml('wp.getRevisions', 1, admin, pw, post_id, ['post_title', 'post_content']), False, {}),
        ('wp-getRevisions-invalid-id', call_xml('wp.getRevisions', 1, admin, pw, 999999), False, {}),
        ('wp-getRevisions-denied-subscriber', call_xml('wp.getRevisions', 1, sub, pw, post_id), False, {}),
        ('wp-restoreRevision-ok', call_xml('wp.restoreRevision', 1, admin, pw, oldest_rev_id), True, {}),
        ('wp-restoreRevision-non-revision', call_xml('wp.restoreRevision', 1, admin, pw, post_id), False, {}),
        ('wp-restoreRevision-invalid-id', call_xml('wp.restoreRevision', 1, admin, pw, 999999), False, {}),
        ('wp-restoreRevision-denied-subscriber', call_xml('wp.restoreRevision', 1, sub, pw, oldest_rev_id), False, {}),

        # Comments (Slice 3)
        ('wp-getComment-approved', call_xml('wp.getComment', 1, admin, pw, approved_comment_id), False, {}),
        ('wp-getComment-hold', call_xml('wp.getComment', 1, admin, pw, hold_comment_id), False, {}),
        ('wp-getComment-spam', call_xml('wp.getComment', 1, admin, pw, spam_comment_id), False, {}),
        ('wp-getComment-invalid-id', call_xml('wp.getComment', 1, admin, pw, 999999), False, {}),
        ('wp-getComment-denied-subscriber', call_xml('wp.getComment', 1, sub, pw, approved_comment_id), False, {}),
        ('wp-getComments-admin-all', call_xml('wp.getComments', 1, admin, pw), False, {}),
        ('wp-getComments-filtered', call_xml('wp.getComments', 1, admin, pw, {
            'status': 'approve',
            'post_id': post_id,
            'post_type': 'post',
            'number': 5,
            'offset': 0,
        }), False, {}),
        ('wp-getComments-subscriber-approved', call_xml('wp.getComments', 1, sub, pw, {'status': 'approve'}), False, {}),
        ('wp-getComments-subscriber-hold-denied', call_xml('wp.getComments', 1, sub, pw, {'status': 'hold'}), False, {}),
        ('wp-getComments-invalid-post-type', call_xml('wp.getComments', 1, admin, pw, {'post_type': 'no_such_type'}), False, {}),
        ('wp-newComment-admin', call_xml('wp.newComment', 1, admin, pw, post_id, {
            'content': 'New XML-RPC comment by admin.',
            'comment_parent': approved_comment_id,
        }), True, {}),
        ('wp-newComment-closed-post', call_xml('wp.newComment', 1, admin, pw, closed_post_id, {
            'content': 'Should fail on closed post.',
        }), False, {}),
        ('wp-newComment-password-post-subscriber', call_xml('wp.newComment', 1, sub, pw, password_post_id, {
            'content': 'Should fail on password post.',
        }), False, {}),
        ('wp-newComment-private-post-subscriber', call_xml('wp.newComment', 1, sub, pw, private_post_id, {
            'content': 'Should fail on private post.',
        }), False, {}),
        ('wp-newComment-empty-content', call_xml('wp.newComment', 1, admin, pw, post_id, {
            'content': '   ',
        }), False, {}),
        ('wp-newComment-invalid-post', call_xml('wp.newComment', 1, admin, pw, 999999, {
            'content': 'Missing post.',
        }), False, {}),
        ('wp-editComment-update', call_xml('wp.editComment', 1, admin, pw, hold_comment_id, {
            'status': 'approve',
            'content': 'Edited XML-RPC comment content.',
            'author': 'Edited Author Name',
            'author_url': 'https://example.org/edited',
            'author_email': 'edited@example.org',
            'date_created_gmt': xmlrpc.client.DateTime('20250701T08:15:00Z'),
        }), True, {}),
        ('wp-editComment-invalid-status', call_xml('wp.editComment', 1, admin, pw, hold_comment_id, {
            'status': 'bogus',
        }), False, {}),
        ('wp-editComment-invalid-id', call_xml('wp.editComment', 1, admin, pw, 999999, {
            'content': 'Nope',
        }), False, {}),
        ('wp-editComment-denied-subscriber', call_xml('wp.editComment', 1, sub, pw, approved_comment_id, {
            'content': 'Nope',
        }), False, {}),
        ('wp-deleteComment-ok', call_xml('wp.deleteComment', 1, admin, pw, approved_comment_id), True, {}),
        ('wp-deleteComment-invalid-id', call_xml('wp.deleteComment', 1, admin, pw, 999999), False, {}),
        ('wp-deleteComment-denied-subscriber', call_xml('wp.deleteComment', 1, sub, pw, approved_comment_id), False, {}),
        ('wp-getCommentCount-ok', call_xml('wp.getCommentCount', 1, admin, pw, post_id), False, {}),
        ('wp-getCommentCount-invalid-id', call_xml('wp.getCommentCount', 1, admin, pw, 999999), False, {}),
        ('wp-getCommentCount-denied-subscriber', call_xml('wp.getCommentCount', 1, sub, pw, post_id), False, {}),

        # Legacy MetaWeblog, Blogger, MovableType & wp.newPage/wp.editPage (Slice 4)
        ('metaWeblog-getPost-ok', call_xml('metaWeblog.getPost', post_id, admin, pw), False, {}),
        ('metaWeblog-getPost-invalid-id', call_xml('metaWeblog.getPost', 999999, admin, pw), False, {}),
        ('metaWeblog-getPost-denied-subscriber', call_xml('metaWeblog.getPost', post_id, sub, pw), False, {}),
        ('metaWeblog-getRecentPosts-default', call_xml('metaWeblog.getRecentPosts', 1, admin, pw), False, {}),
        ('metaWeblog-getRecentPosts-limit-2', call_xml('metaWeblog.getRecentPosts', 1, admin, pw, 2), False, {}),
        ('metaWeblog-getRecentPosts-denied-subscriber', call_xml('metaWeblog.getRecentPosts', 1, sub, pw), False, {}),
        ('metaWeblog-newPost-rich', call_xml('metaWeblog.newPost', 1, admin, pw, {
            'title': 'MetaWeblog Created Post',
            'description': 'Intro with https://example.org/uploads/xmlrpc-attach.txt.',
            'mt_text_more': 'Extended body text.',
            'mt_excerpt': 'MetaWeblog excerpt.',
            'categories': ['XML-RPC Fixture Cat'],
            'mt_keywords': 'XML-RPC Fixture Tag, MetaWeblog New Tag',
            'mt_allow_comments': 'open',
            'mt_allow_pings': 1,
            'mt_tb_ping_urls': ['https://example.org/ping-target'],
            'wp_slug': 'metaweblog-created-post',
            'wp_post_format': 'aside',
            'sticky': True,
            'dateCreated': xmlrpc.client.DateTime('20250615T14:20:00'),
            'custom_fields': [
                {'key': 'mw_created_cf', 'value': 'mw_cf_val'},
            ],
            'enclosure': {
                'url': 'https://example.org/mw-audio.mp3',
                'length': 8192,
                'type': 'audio/mpeg',
            },
        }, 1), True, {}),
        ('metaWeblog-newPost-draft-numeric', call_xml('metaWeblog.newPost', 1, admin, pw, {
            'title': 'MetaWeblog Draft Post',
            'description': 'Draft body.',
            'mt_allow_comments': 2,
            'mt_allow_pings': 0,
            'post_status': 'pending',
        }, 0), True, {}),
        ('metaWeblog-newPost-invalid-type', call_xml('metaWeblog.newPost', 1, admin, pw, {
            'post_type': 'attachment',
            'title': 'Bad Type',
        }, 1), False, {}),
        ('metaWeblog-newPost-invalid-format', call_xml('metaWeblog.newPost', 1, admin, pw, {
            'title': 'Bad Format',
            'wp_post_format': 'bogus_format',
        }, 1), False, {}),
        ('metaWeblog-newPost-invalid-author', call_xml('metaWeblog.newPost', 1, admin, pw, {
            'title': 'Bad Author',
            'wp_author_id': 999999,
        }, 1), False, {}),
        ('metaWeblog-newPost-denied-contributor-publish', call_xml('metaWeblog.newPost', 1, contributor, pw, {
            'title': 'Denied Publish',
        }, 1), False, {}),
        ('metaWeblog-newPost-denied-subscriber', call_xml('metaWeblog.newPost', 1, sub, pw, {
            'title': 'Denied Sub',
        }, 0), False, {}),
        ('metaWeblog-editPost-rich', call_xml('metaWeblog.editPost', post_id, admin, pw, {
            'title': 'MetaWeblog Edited Title',
            'description': 'MetaWeblog edited body.',
            'mt_text_more': 'Edited more text.',
            'mt_excerpt': 'Edited excerpt.',
            'categories': ['XML-RPC Child Cat'],
            'mt_keywords': ['EditedTagOne', 'EditedTagTwo'],
            'mt_allow_comments': 'closed',
            'mt_allow_pings': 'closed',
            'wp_slug': 'metaweblog-edited-slug',
            'wp_post_format': 'quote',
            'sticky': True,
            'date_created_gmt': xmlrpc.client.DateTime('20250620T09:00:00Z'),
            'custom_fields': [
                {'id': post_meta_id, 'key': 'xmlrpc_post_key', 'value': 'mw_edited_val'},
                {'id': post_delete_meta_id},
            ],
        }, 1), True, {}),
        ('metaWeblog-editPost-preserve-categories', call_xml('metaWeblog.editPost', post_id, admin, pw, {
            'title': 'Keep Existing Categories',
            'description': 'Body without categories key.',
        }, 1), True, {}),
        ('metaWeblog-editPost-change-type-denied', call_xml('metaWeblog.editPost', post_id, admin, pw, {
            'post_type': 'page',
            'title': 'Type Change',
        }, 1), False, {}),
        ('metaWeblog-editPost-invalid-id', call_xml('metaWeblog.editPost', 999999, admin, pw, {
            'title': 'Missing',
        }, 1), False, {}),
        ('metaWeblog-editPost-invalid-format', call_xml('metaWeblog.editPost', post_id, admin, pw, {
            'wp_post_format': 'nope_format',
        }, 1), False, {}),
        ('metaWeblog-editPost-denied-author', call_xml('metaWeblog.editPost', post_id, author, pw, {
            'title': 'Denied Edit',
        }, 1), False, {}),
        ('wp-newPage-ok', call_xml('wp.newPage', 1, admin, pw, {
            'title': 'XML-RPC Created Page',
            'description': 'Page intro.',
            'mt_text_more': 'Page extended.',
            'wp_page_parent_id': parent_page_id,
            'wp_page_order': 7,
            'wp_page_template': 'default',
            'page_status': 'publish',
            'custom_fields': [
                {'key': 'new_page_cf', 'value': 'page_val'},
            ],
        }, 1), True, {}),
        ('wp-newPage-denied-author', call_xml('wp.newPage', 1, author, pw, {
            'title': 'Denied Page',
        }, 1), False, {}),
        ('wp-editPage-ok', call_xml('wp.editPage', 1, child_page_id, admin, pw, {
            'title': 'XML-RPC Edited Child Page',
            'description': 'Edited child page body.',
            'wp_page_order': 9,
            'wp_slug': 'xmlrpc-edited-child-page',
        }, 1), True, {}),
        ('wp-editPage-not-a-page', call_xml('wp.editPage', 1, post_id, admin, pw, {
            'title': 'Not a Page',
        }, 1), False, {}),
        ('wp-editPage-invalid-id', call_xml('wp.editPage', 1, 999999, admin, pw, {
            'title': 'Missing Page',
        }, 1), False, {}),
        ('wp-editPage-denied-author', call_xml('wp.editPage', 1, child_page_id, author, pw, {
            'title': 'Denied Page Edit',
        }, 1), False, {}),
        ('blogger-getPost-ok', call_xml('blogger.getPost', 'appkey', post_id, admin, pw), False, {}),
        ('blogger-getPost-invalid-id', call_xml('blogger.getPost', 'appkey', 999999, admin, pw), False, {}),
        ('blogger-getPost-denied-subscriber', call_xml('blogger.getPost', 'appkey', post_id, sub, pw), False, {}),
        ('blogger-getRecentPosts-limit-2', call_xml('blogger.getRecentPosts', 'appkey', 1, admin, pw, 2), False, {}),
        ('blogger-getRecentPosts-denied-subscriber', call_xml('blogger.getRecentPosts', 'appkey', 1, sub, pw, 2), False, {}),
        ('blogger-newPost-publish', call_xml(
            'blogger.newPost', 'appkey', 1, admin, pw,
            f'<title>Blogger Published Post</title><category>{cat_id}</category>Blogger body with https://example.org/uploads/xmlrpc-attach.txt.',
            1,
        ), True, {}),
        ('blogger-newPost-draft-plain', call_xml(
            'blogger.newPost', 'appkey', 1, admin, pw,
            'Plain blogger draft body without tags.',
            0,
        ), True, {}),
        ('blogger-newPost-denied-contributor-publish', call_xml(
            'blogger.newPost', 'appkey', 1, contributor, pw,
            '<title>Denied</title>Body',
            1,
        ), False, {}),
        ('blogger-newPost-denied-subscriber', call_xml(
            'blogger.newPost', 'appkey', 1, sub, pw,
            '<title>Denied</title>Body',
            0,
        ), False, {}),
        ('blogger-editPost-ok', call_xml(
            'blogger.editPost', 'appkey', post_id, admin, pw,
            f'<title>Blogger Edited Title</title><category>{child_cat_id}</category>Blogger edited content.',
            1,
        ), True, {}),
        ('blogger-editPost-not-a-post', call_xml(
            'blogger.editPost', 'appkey', child_page_id, admin, pw,
            '<title>Not Post</title>Body',
            1,
        ), False, {}),
        ('blogger-editPost-invalid-id', call_xml(
            'blogger.editPost', 'appkey', 999999, admin, pw,
            '<title>Missing</title>Body',
            1,
        ), False, {}),
        ('blogger-editPost-denied-author', call_xml(
            'blogger.editPost', 'appkey', post_id, author, pw,
            '<title>Denied</title>Body',
            1,
        ), False, {}),
        ('blogger-deletePost-ok', call_xml('blogger.deletePost', 'appkey', post_id, admin, pw), True, {}),
        ('metaWeblog-deletePost-alias-ok', call_xml('metaWeblog.deletePost', 'appkey', post_id, admin, pw), True, {}),
        ('blogger-deletePost-not-a-post', call_xml('blogger.deletePost', 'appkey', child_page_id, admin, pw), False, {}),
        ('blogger-deletePost-denied-subscriber', call_xml('blogger.deletePost', 'appkey', post_id, sub, pw), False, {}),
        ('mt-getRecentPostTitles-limit-3', call_xml('mt.getRecentPostTitles', 1, admin, pw, 3), False, {}),
        ('mt-getRecentPostTitles-subscriber', call_xml('mt.getRecentPostTitles', 1, sub, pw, 3), False, {}),
        ('mt-getPostCategories-ok', call_xml('mt.getPostCategories', post_id, admin, pw), False, {}),
        ('mt-getPostCategories-invalid-id', call_xml('mt.getPostCategories', 999999, admin, pw), False, {}),
        ('mt-getPostCategories-denied-subscriber', call_xml('mt.getPostCategories', post_id, sub, pw), False, {}),
        ('mt-setPostCategories-ok', call_xml('mt.setPostCategories', post_id, admin, pw, [
            {'categoryId': cat_id, 'isPrimary': True},
            {'categoryId': child_cat_id, 'isPrimary': False},
        ]), True, {}),
        ('mt-setPostCategories-invalid-id', call_xml('mt.setPostCategories', 999999, admin, pw, [
            {'categoryId': cat_id},
        ]), False, {}),
        ('mt-setPostCategories-denied-subscriber', call_xml('mt.setPostCategories', post_id, sub, pw, [
            {'categoryId': cat_id},
        ]), False, {}),
        ('mt-getTrackbackPings-ok', call_xml('mt.getTrackbackPings', post_id), False, {}),
        ('mt-getTrackbackPings-none', call_xml('mt.getTrackbackPings', closed_post_id), False, {}),
        ('mt-getTrackbackPings-invalid-id', call_xml('mt.getTrackbackPings', 999999), False, {}),
        ('mt-publishPost-ok', call_xml('mt.publishPost', draft_post_id, admin, pw), True, {}),
        ('mt-publishPost-invalid-id', call_xml('mt.publishPost', 999999, admin, pw), False, {}),
        ('mt-publishPost-denied-contributor', call_xml('mt.publishPost', draft_post_id, contributor, pw), False, {}),

        # Media & Pingbacks (Slice 5)
        ('wp-getMediaItem-attached', call_xml('wp.getMediaItem', 1, admin, pw, attached_att_id), False, {}),
        ('wp-getMediaItem-unattached', call_xml('wp.getMediaItem', 1, admin, pw, unattached_att_id), False, {}),
        ('wp-getMediaItem-invalid-id', call_xml('wp.getMediaItem', 1, admin, pw, 999999), False, {}),
        ('wp-getMediaItem-not-attachment', call_xml('wp.getMediaItem', 1, admin, pw, post_id), False, {}),
        ('wp-getMediaItem-denied-subscriber', call_xml('wp.getMediaItem', 1, sub, pw, attached_att_id), False, {}),
        ('wp-getMediaLibrary-all', call_xml('wp.getMediaLibrary', 1, admin, pw), False, {}),
        ('wp-getMediaLibrary-by-parent', call_xml('wp.getMediaLibrary', 1, admin, pw, {'parent_id': post_id}), False, {}),
        ('wp-getMediaLibrary-unattached', call_xml('wp.getMediaLibrary', 1, admin, pw, {'parent_id': 0}), False, {}),
        ('wp-getMediaLibrary-by-mime', call_xml('wp.getMediaLibrary', 1, admin, pw, {'mime_type': 'image/jpeg'}), False, {}),
        ('wp-getMediaLibrary-paged', call_xml('wp.getMediaLibrary', 1, admin, pw, {'number': 1, 'offset': 0}), False, {}),
        ('wp-getMediaLibrary-denied-subscriber', call_xml('wp.getMediaLibrary', 1, sub, pw), False, {}),
        ('metaWeblog-newMediaObject-text', call_xml('metaWeblog.newMediaObject', 1, admin, pw, {
            'name': 'xmlrpc-note.txt',
            'type': 'text/plain',
            'bits': xmlrpc.client.Binary(b'Hello from XML-RPC media upload!'),
        }), True, {}),
        ('wp-uploadFile-png-attached', call_xml('wp.uploadFile', 1, admin, pw, {
            'name': 'xmlrpc-pixel.png',
            'type': 'image/png',
            'bits': xmlrpc.client.Binary(TINY_PNG),
            'post_id': post_id,
        }), True, {}),
        ('metaWeblog-newMediaObject-insufficient-args', call_xml('metaWeblog.newMediaObject', 1, admin, pw), False, {}),
        ('metaWeblog-newMediaObject-invalid-data-missing-name', call_xml('metaWeblog.newMediaObject', 1, admin, pw, {
            'type': 'text/plain',
            'bits': xmlrpc.client.Binary(b'abc'),
        }), False, {}),
        ('metaWeblog-newMediaObject-invalid-data-nonstring-bits', call_xml('metaWeblog.newMediaObject', 1, admin, pw, {
            'name': 'bad-bits.txt',
            'type': 'text/plain',
            'bits': 12345,
        }), False, {}),
        ('metaWeblog-newMediaObject-invalid-data-empty-sanitized-name', call_xml('metaWeblog.newMediaObject', 1, admin, pw, {
            'name': '///',
            'type': 'text/plain',
            'bits': xmlrpc.client.Binary(b'abc'),
        }), False, {}),
        ('metaWeblog-newMediaObject-disallowed-type', call_xml('metaWeblog.newMediaObject', 1, admin, pw, {
            'name': 'disallowed.php',
            'type': 'application/x-php',
            'bits': xmlrpc.client.Binary(b'<?php echo 1;'),
        }), False, {}),
        ('metaWeblog-newMediaObject-denied-subscriber', call_xml('metaWeblog.newMediaObject', 1, sub, pw, {
            'name': 'denied.txt',
            'type': 'text/plain',
            'bits': xmlrpc.client.Binary(b'denied'),
        }), False, {}),
        ('metaWeblog-newMediaObject-denied-parent-author', call_xml('metaWeblog.newMediaObject', 1, author, pw, {
            'name': 'denied-parent.txt',
            'type': 'text/plain',
            'bits': xmlrpc.client.Binary(b'denied parent'),
            'post_id': post_id,
        }), True, {}),
        ('pingback-getPingbacks-ok', call_xml('pingback.extensions.getPingbacks', pb_target_url), False, {}),
        ('pingback-getPingbacks-none', call_xml('pingback.extensions.getPingbacks', pb_closed_url), False, {}),
        ('pingback-getPingbacks-missing-post', call_xml('pingback.extensions.getPingbacks', f'{home}/?p=999999'), False, {}),
        ('pingback-getPingbacks-external-url', call_xml('pingback.extensions.getPingbacks', 'https://other-site.example/post'), False, {}),
        ('pingback-ping-invalid-source', call_xml('pingback.ping', 'not-a-valid-url', pb_target_url), False, {}),
        ('pingback-ping-not-our-site', call_xml('pingback.ping', pb_source_url, 'https://other-site.example/?p=1'), False, {}),
        ('pingback-ping-missing-target', call_xml('pingback.ping', pb_source_url, f'{home}/?p=999999'), False, {}),
        ('pingback-ping-self-target', call_xml('pingback.ping', pb_target_url, pb_target_url), False, {}),
        ('pingback-ping-pings-closed', call_xml('pingback.ping', pb_source_url, pb_closed_url), False, {}),
        ('pingback-ping-duplicate-48', call_xml('pingback.ping', pb_existing_url, pb_target_url), False, {}),
        ('pingback-ping-no-link-in-source', call_xml('pingback.ping', pb_nolink_url, pb_target_url), False, {}),
        ('pingback-ping-register-ok', call_xml('pingback.ping', pb_source_url, pb_target_url), True, {}),
    ]


def form_body(fields):
    return urllib.parse.urlencode(fields).encode('utf-8')


def trackback_programs(data):
    p = data['posts']
    post_id = p['post_id']
    closed_post_id = p['closed_post_id']
    parent_page_id = p['parent_page_id']
    form_hdr = {'Content-Type': 'application/x-www-form-urlencoded'}
    long_title = 'Long Trackback Title ' + ('A' * 260) + ' & "quotes" <b>tag</b>'
    long_excerpt = 'Line one\nLine two ' + ('B' * 270) + " O'Reilly & <script>alert(1)</script>"

    # (name, [(method, path, headers, body)], mutates, options_override)
    return [
        # GET requests and missing/invalid ID handling
        ('trackback-get-no-id', [('GET', '/wp-trackback.php', {}, b'')], False, {}),
        ('trackback-get-tb-id', [('GET', '/wp-trackback.php?tb_id=1', {}, b'')], False, {}),
        ('trackback-get-post-redirect', [('GET', f'/wp-trackback.php?p={post_id}', {}, b'')], False, {}),
        ('trackback-get-page-redirect', [('GET', f'/wp-trackback.php?p={parent_page_id}', {}, b'')], False, {}),
        ('trackback-get-index-tb', [('GET', f'/?p={post_id}&tb=1', {}, b'')], False, {}),
        ('trackback-get-missing-post', [('GET', '/wp-trackback.php?p=999999', {}, b'')], False, {}),

        # POST validation, partial fields, UTF-7 die, and closed pings
        ('trackback-post-empty-redirect', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, b'')], False, {}),
        ('trackback-post-missing-id', [('POST', '/wp-trackback.php', form_hdr, form_body({
            'url': 'https://tb.example/no-id',
            'title': 'No ID Post',
            'blog_name': 'Sender Blog',
        }))], False, {}),
        ('trackback-post-partial-blogname', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'blog_name': 'Only Blog Name',
        }))], False, {}),
        ('trackback-post-partial-url-only', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/url-only',
        }))], False, {}),
        ('trackback-post-partial-title-only', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'title': 'Title Only',
        }))], False, {}),
        ('trackback-post-utf7-die', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/utf7',
            'title': 'UTF-7 Attempt',
            'charset': 'utf-7',
            'blog_name': 'Sender',
        }))], False, {}),
        ('trackback-post-pings-closed', [('POST', f'/wp-trackback.php?p={closed_post_id}', form_hdr, form_body({
            'url': 'https://tb.example/closed',
            'title': 'Closed Target',
            'excerpt': 'Should fail because pings are closed.',
            'blog_name': 'Sender Blog',
        }))], False, {}),

        # Duplicate against pre-existing trackback fixture URL
        ('trackback-post-duplicate-existing-url', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://example.org/tb-source',
            'title': 'Duplicate URL Trackback',
            'excerpt': 'Already registered.',
            'blog_name': 'Another Blog',
        }))], False, {}),

        # Mutating trackback registrations with full DB state comparison
        ('trackback-post-register-ok', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/post-1',
            'title': 'Hello Trackback',
            'excerpt': 'Short trackback excerpt.',
            'blog_name': 'Remote Sender Blog',
        }))], True, {}),
        ('trackback-post-via-index-tb', [('POST', f'/?p={post_id}&tb=1', form_hdr, form_body({
            'url': 'https://tb.example/via-index',
            'title': 'Index TB Trackback',
            'excerpt': 'Sent via index.php?tb=1.',
            'blog_name': 'Index Sender',
        }))], True, {}),
        ('trackback-post-p-in-body', [('POST', '/wp-trackback.php', form_hdr, form_body({
            'p': str(post_id),
            'url': 'https://tb.example/p-in-body',
            'title': 'Body Post ID',
            'excerpt': 'Post ID passed in POST body.',
            'blog_name': 'Body Sender',
        }))], True, {}),
        ('trackback-post-page-ok', [('POST', f'/wp-trackback.php?p={parent_page_id}', form_hdr, form_body({
            'url': 'https://tb.example/page-target',
            'title': 'Page Trackback',
            'excerpt': 'Trackback targeting a page.',
            'blog_name': 'Page Sender',
        }))], True, {}),
        ('trackback-post-html-quotes-long', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/long-html?a=1&b=2',
            'title': long_title,
            'excerpt': long_excerpt,
            'blog_name': "O'Brien's <b>Blog</b> & Co",
        }))], True, {}),
        ('trackback-post-iso-8859-1', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/latin1',
            'title': 'Cafe Latin1',
            'excerpt': 'Plain ASCII under ISO-8859-1.',
            'blog_name': 'Latin1 Blog',
            'charset': 'iso-8859-1',
        }))], True, {}),
        ('trackback-post-ascii-charset', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/ascii-conv',
            'title': 'Caf\u00e9',
            'excerpt': 'R\u00e9sum\u00e9',
            'blog_name': 'Na\u00efve',
            'charset': 'ASCII',
        }))], True, {}),
        ('trackback-post-duplicate-seq', [
            ('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
                'url': 'https://tb.example/seq-dup',
                'title': 'First Trackback',
                'excerpt': 'First body.',
                'blog_name': 'Seq Blog',
            })),
            ('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
                'url': 'https://tb.example/seq-dup',
                'title': 'Second Trackback',
                'excerpt': 'Second body.',
                'blog_name': 'Seq Blog',
            })),
        ], True, {}),
        ('trackback-post-flood-429', [
            ('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
                'url': 'https://tb.example/flood-1',
                'title': 'Flood One',
                'excerpt': 'First fast trackback.',
                'blog_name': 'Flood Blog',
            })),
            ('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
                'url': 'https://tb.example/flood-2',
                'title': 'Flood Two',
                'excerpt': 'Second fast trackback.',
                'blog_name': 'Flood Blog',
            })),
        ], True, {}),
        ('trackback-post-moderation-hold', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/mod-hold',
            'title': 'Moderated Trackback',
            'excerpt': 'Held for moderation.',
            'blog_name': 'Mod Sender',
        }))], True, {'comment_moderation': '1', 'moderation_notify': '0', 'comments_notify': '0'}),
        ('trackback-post-disallowed-trash', [('POST', f'/wp-trackback.php?p={post_id}', form_hdr, form_body({
            'url': 'https://tb.example/disallowed',
            'title': 'Trackback with forbiddenword',
            'excerpt': 'Should be trashed.',
            'blog_name': 'Trash Sender',
        }))], True, {'disallowed_keys': 'forbiddenword', 'moderation_notify': '0', 'comments_notify': '0'}),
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
        target_root = local / 'xmlrpc-target'
        uploads = {'reference': Path(data['uploads']), 'wprs': target_root / 'wp-content' / 'uploads'}
        shutil.rmtree(target_root, ignore_errors=True)
        uploads['wprs'].mkdir(parents=True)
        for rel, src in snapshot_uploads(uploads['reference']).items():
            dst = uploads['wprs'] / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)

        with (local / 'xmlrpc-server.log').open('w') as log:
            server = subprocess.Popen(
                [str(binary), 'serve', '--config', str(config), '--root', str(target_root),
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

            all_programs = [
                (name, [('POST', '/xmlrpc.php', {'Content-Type': 'text/xml'}, body)], mutates, options)
                for name, body, mutates, options in programs(data)
            ] + trackback_programs(data)

            for name, requests, mutates, options in all_programs:
                current[0] = name
                if mutates or options:
                    prepare_program_checkpoint()
                    before_uploads = {side: snapshot_uploads(path) for side, path in uploads.items()}
                    try:
                        if options:
                            data['case'] = {'options': options}
                            payload.write_text(json.dumps(data))
                            chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                            checked('transfer')
                        errors = run_requests(requests, fetch, base)
                        if mutates:
                            errors.extend(compare_uploads(uploads, before_uploads))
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
                        for side, path in uploads.items():
                            for rel, file in snapshot_uploads(path).items():
                                if rel not in before_uploads[side]:
                                    file.unlink(missing_ok=True)
                        if program_checkpoint.exists():
                            native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                            snapshot('transfer')
                else:
                    errors = run_requests(requests, fetch, base)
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


def snapshot_uploads(root):
    if not root.exists():
        return {}
    return {
        str(path.relative_to(root)): path
        for path in sorted(root.rglob('*'))
        if path.is_file()
    }


def compare_uploads(uploads, before):
    new = {
        side: {rel: path for rel, path in snapshot_uploads(root).items() if rel not in before[side]}
        for side, root in uploads.items()
    }
    errors = []
    if sorted(new['reference']) != sorted(new['wprs']):
        errors.append({
            'field': 'uploads',
            'reference': sorted(new['reference']),
            'wprs': sorted(new['wprs']),
        })
        return errors
    for rel, path in new['reference'].items():
        if path.read_bytes() != new['wprs'][rel].read_bytes():
            errors.append({'field': 'uploads', 'file': rel, 'diff': 'file contents differ'})
    return errors


def run_requests(requests, fetch, base):
    origins = {'reference': instance.reference_base(), 'wprs': base}
    errors = []
    for idx, (method, path, headers, body) in enumerate(requests):
        responses = {}
        fixed_clock.step()

        def send(side):
            responses[side] = fetch(origins[side], path, dict(headers), method, body)

        threads = [threading.Thread(target=send, args=(side,)) for side in origins]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        for side in origins:
            if side not in responses:
                raise RuntimeError(f'Request {method} {path} failed on {side}')
        step_diffs = list(differences(normalized(responses['reference']), normalized(responses['wprs'])))
        if len(requests) > 1 and step_diffs:
            errors.extend({'step': idx, **d} for d in step_diffs)
        else:
            errors.extend(step_diffs)
    return errors


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SUITE)
