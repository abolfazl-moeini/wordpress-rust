"""wp-admin/edit-tags.php and term.php: PHP-vs-Rust responses for the
category and tag screens, and full database state after each form post or
action link.

Setup creates the role sessions (admin-screens-check.php) and the terms the
screens list (admin-terms-check.php), transfers the snapshot and sends the
same request to both servers on one fixed second (harness/fixed_clock.py):
screen reads may share a second, each write gets a later one. Each program
restores its own checkpoint. All mutation is restricted to the named
disposable fixture databases.
"""
import json
import os
import subprocess
import threading
import re
import shutil
import time
from urllib.parse import urlencode

import fixed_clock
import instance
from compare import differences, normalized

SCREEN_SUITE = 'admin:edit-tags'
WRITE_SUITE = 'admin:term-writes'

# (case, role, path with query) for GETs of the term screens.
SCREENS = [
    ('category', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category'),
    ('post-tag', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag'),
    ('no-taxonomy', 'administrator', '/wp-admin/edit-tags.php'),
    ('unknown-taxonomy', 'administrator', '/wp-admin/edit-tags.php?taxonomy=frob'),
    ('explicit-post-type', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&post_type=post'),
    ('category-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&paged=2'),
    ('tag-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&paged=2'),
    ('category-page-past-end', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&paged=9'),
    ('category-page-zero', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&paged=0'),
    ('category-search', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&s=zeta'),
    ('category-search-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&s=zeta&paged=2'),
    ('category-search-children', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&s=child'),
    ('tag-search-padded', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&s=+salt+'),
    ('tag-search-empty', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&s=nomatch'),
    ('tag-search-blank', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&s='),
    ('category-orderby-slug-desc', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&orderby=slug&order=desc'),
    ('category-orderby-name', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&orderby=name'),
    ('category-orderby-name-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&orderby=name&paged=2'),
    ('tag-orderby-name-desc', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&orderby=name&order=desc'),
    ('tag-order-only', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&order=desc'),
    ('category-message-added', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&message=1'),
    ('tag-message-error', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&message=4&error=1'),
    ('tag-message-deleted-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&message=6&paged=2'),
    ('category-message-unknown', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&message=9'),
    ('category-message-zero', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&message=0'),
    ('category-editor', 'editor', '/wp-admin/edit-tags.php?taxonomy=category'),
    ('tag-editor-page-2', 'editor', '/wp-admin/edit-tags.php?taxonomy=post_tag&paged=2'),
    ('category-author', 'author', '/wp-admin/edit-tags.php?taxonomy=category'),
    ('tag-contributor', 'contributor', '/wp-admin/edit-tags.php?taxonomy=post_tag'),
    ('tag-subscriber', 'subscriber', '/wp-admin/edit-tags.php?taxonomy=post_tag'),
    ('term-category', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID={alpha}&post_type=post'
     '&wp_http_referer=%2Fwp-admin%2Fedit-tags.php%3Ftaxonomy%3Dcategory'),
    ('term-category-child', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID={beta}'),
    ('term-default-category', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID={default}'),
    ('term-tag', 'administrator', '/wp-admin/term.php?taxonomy=post_tag&tag_ID={salt}&post_type=post'),
    ('term-updated', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID={zeta}&post_type=post'
     '&wp_http_referer=%2Fwp-admin%2Fedit-tags.php%3Ftaxonomy%3Dcategory%26paged%3D2&message=3'),
    ('term-not-updated', 'administrator', '/wp-admin/term.php?taxonomy=post_tag&tag_ID={salt}&message=5&error=1'),
    ('term-no-id', 'administrator', '/wp-admin/term.php?taxonomy=category'),
    ('term-no-taxonomy', 'administrator', '/wp-admin/term.php?tag_ID={salt}'),
    ('term-wrong-taxonomy', 'administrator', '/wp-admin/term.php?taxonomy=post_tag&tag_ID={alpha}'),
    ('term-missing', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID=9999'),
    ('term-editor', 'editor', '/wp-admin/term.php?taxonomy=category&tag_ID={alpha}'),
    ('term-author', 'author', '/wp-admin/term.php?taxonomy=post_tag&tag_ID={salt}'),
    ('tag-editor-hidden-columns', 'editor', '/wp-admin/edit-tags.php?taxonomy=post_tag&s=nomatch'),
    ('tag-excerpt-mode', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag', 'posts_list_mode%3Dexcerpt'),
    ('category-page-type', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&post_type=page'),
    ('tag-page-type-search', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&post_type=page&s=salt'),
    ('term-page-type-no-id', 'administrator', '/wp-admin/term.php?taxonomy=category&post_type=page'),
    ('term-page-type', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID={alpha}&post_type=page'),
    ('link-category', 'administrator', '/wp-admin/edit-tags.php?taxonomy=link_category'),
    ('link-category-editor', 'editor', '/wp-admin/edit-tags.php?taxonomy=link_category&message=2'),
    ('pattern-category', 'administrator', '/wp-admin/edit-tags.php?taxonomy=wp_pattern_category'),
    ('pattern-category-block', 'administrator', '/wp-admin/edit-tags.php?taxonomy=wp_pattern_category&post_type=wp_block&message=1'),
    ('pattern-category-author', 'author', '/wp-admin/edit-tags.php?taxonomy=wp_pattern_category&post_type=wp_block'),
    ('term-link-category', 'administrator', '/wp-admin/term.php?taxonomy=link_category&tag_ID={friends}'),
    ('term-pattern-category', 'administrator', '/wp-admin/term.php?taxonomy=wp_pattern_category&tag_ID={hero}&post_type=wp_block&message=3'),
    # edit.php filtered by the list's Count links, with the nested category dropdown.
    ('posts-all-nested-categories', 'administrator', '/wp-admin/edit.php'),
    ('posts-category-filter', 'administrator', '/wp-admin/edit.php?cat={beta}'),
    ('posts-category-name', 'administrator', '/wp-admin/edit.php?category_name=alpha'),
    ('posts-tag', 'administrator', '/wp-admin/edit.php?tag=salt-pepper'),
    ('patterns-list', 'administrator', '/wp-admin/edit.php?post_type=wp_block'),
    ('patterns-drafts', 'administrator', '/wp-admin/edit.php?post_type=wp_block&post_status=draft'),
    ('patterns-search', 'administrator', '/wp-admin/edit.php?post_type=wp_block&s=hero'),
    ('patterns-by-category', 'administrator', '/wp-admin/edit.php?taxonomy=wp_pattern_category&term=hero-sections&post_type=wp_block'),
    ('patterns-editor', 'editor', '/wp-admin/edit.php?post_type=wp_block'),
    ('patterns-author', 'author', '/wp-admin/edit.php?post_type=wp_block'),
    ('patterns-contributor', 'contributor', '/wp-admin/edit.php?post_type=wp_block'),
    # Appearance screens the block theme does not support.
    ('nav-menus', 'administrator', '/wp-admin/nav-menus.php'),
    ('nav-menus-editor', 'editor', '/wp-admin/nav-menus.php'),
    ('widgets', 'administrator', '/wp-admin/widgets.php'),
    ('widgets-author', 'author', '/wp-admin/widgets.php'),
    ('term-quoted', 'administrator', '/wp-admin/term.php?taxonomy=post_tag&tag_ID={quoted}'),
    ('edit-action', 'administrator', '/wp-admin/edit-tags.php?action=edit&taxonomy=category&tag_ID={alpha}'),
    ('edit-action-missing', 'administrator', '/wp-admin/edit-tags.php?action=edit&taxonomy=category&tag_ID=9999'),
    ('post-format-hidden', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_format'),
    ('menu-taxonomy-hidden', 'author', '/wp-admin/edit-tags.php?taxonomy=nav_menu'),
    ('term-hidden', 'administrator', '/wp-admin/term.php?taxonomy=post_format&tag_ID={aside}'),
    ('term-hidden-unknown-taxonomy', 'administrator', '/wp-admin/term.php?taxonomy=frob&tag_ID={aside}'),
    ('term-hidden-missing', 'administrator', '/wp-admin/term.php?taxonomy=post_format&tag_ID=9999'),
    ('term-hidden-wrong-taxonomy', 'administrator', '/wp-admin/term.php?taxonomy=post_format&tag_ID={alpha}'),
    ('term-unregistered-taxonomy', 'administrator', '/wp-admin/term.php?taxonomy=frob&tag_ID={invalid}'),
    ('term-hidden-no-id', 'administrator', '/wp-admin/term.php?taxonomy=nav_menu&post_type=page'),
]


def add_form(taxonomy, name, extra=()):
    """The Add form's fields as the non-JS browser posts them."""
    fields = [('action', 'add-tag'), ('screen', 'edit-' + taxonomy), ('taxonomy', taxonomy), ('post_type', 'post'),
              ('_wpnonce_add-tag', '{nonce:add}'), ('_wp_http_referer', '/wp-admin/edit-tags.php?taxonomy=' + taxonomy),
              ('tag-name', name), ('slug', '')]
    if taxonomy == 'category':
        fields.append(('parent', '-1'))
    fields += [('description', ''), ('submit', 'Add Category' if taxonomy == 'category' else 'Add Tag')]
    overrides = dict(extra)
    return [(key, overrides.pop(key, value)) for key, value in fields] + list(overrides.items())


def bulk_form(taxonomy, ids, action='delete', extra=()):
    """The list table form with checked rows."""
    return [('taxonomy', taxonomy), ('post_type', 'post'), ('_wpnonce', '{nonce:bulk}'),
            ('_wp_http_referer', '/wp-admin/edit-tags.php?taxonomy=' + taxonomy), ('action', action), ('paged', '1'),
            *[('delete_tags[]', '{%s}' % name) for name in ids], ('action2', '-1'), *extra]


def delete_link(taxonomy, name, nonce=None):
    return '/wp-admin/edit-tags.php?action=delete&taxonomy=%s&tag_ID={%s}&_wpnonce={nonce:delete:%s}' % (
        taxonomy, name, nonce or name)


def edit_form(taxonomy, term, extra=()):
    """The term.php form's fields."""
    fields = [('action', 'editedtag'), ('tag_ID', '{%s}' % term), ('taxonomy', taxonomy),
              ('_wp_original_http_referer', ''), ('_wpnonce', '{nonce:update:%s}' % term),
              ('_wp_http_referer', '/wp-admin/term.php?taxonomy=%s&tag_ID={%s}&post_type=post' % (taxonomy, term)),
              ('name', 'Renamed term'), ('slug', '')]
    if taxonomy == 'category':
        fields.append(('parent', '-1'))
    fields.append(('description', 'Updated <em>text</em>'))
    overrides = dict(extra)
    return [(key, overrides.pop(key, value)) for key, value in fields] + list(overrides.items())


def ajax_add(taxonomy, name, extra=()):
    """$('#addtag').serialize(): the Add form without its submit button."""
    return [(k, v) for k, v in add_form(taxonomy, name, extra) if k != 'submit']


def inline(taxonomy, term, name, slug, extra=()):
    """inlineEditTax.save(): the Quick Edit inputs, then its parameters."""
    fields = [('name', name), ('slug', slug), ('_inline_edit', '{nonce:inline}'), ('taxonomy', taxonomy),
              ('post_type', 'post'), ('action', 'inline-save-tax'), ('tax_type', 'tag'), ('tax_ID', '{%s}' % term),
              ('taxonomy', taxonomy)]
    overrides = dict(extra)
    return [(key, overrides.get(key, value)) for key, value in fields]


AJAX = '/wp-admin/admin-ajax.php'
HOME = 'http://127.0.0.1:8081'
LIST = HOME + '/wp-admin/edit-tags.php?taxonomy='
# (program, role, method, path, form fields or None, Referer header or None)
PROGRAMS = [
    ('add-category', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('category', 'Delta new', [('description', 'Fresh <b>bold</b> & <script>x</script> text')]), None),
    ('add-category-child', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('category', 'Child of alpha', [('parent', '{alpha}'), ('slug', 'Custom Slug')]), None),
    ('add-category-missing-parent', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('category', 'Lost child', [('parent', '9999')]), None),
    ('add-tag', 'administrator', 'POST', '/wp-admin/edit-tags.php', add_form('post_tag', 'Fresh tag'), None),
    ('add-tag-taken-slug', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('post_tag', 'Another pepper', [('slug', 'pepper-only')]), None),
    ('add-tag-duplicate', 'administrator', 'POST', '/wp-admin/edit-tags.php', add_form('post_tag', 'Harness tag'), None),
    ('add-tag-empty-name', 'administrator', 'POST', '/wp-admin/edit-tags.php', add_form('post_tag', '   '), None),
    ('add-tag-bad-nonce', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('post_tag', 'Never added', [('_wpnonce_add-tag', '0123456789')]), None),
    ('add-tag-referer-args', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('post_tag', 'Referred tag', [('_wp_http_referer', '/wp-admin/edit-tags.php?taxonomy=post_tag&message=3&error=1&paged=2&s=salt')]), None),
    ('add-tag-editor', 'editor', 'POST', '/wp-admin/edit-tags.php', add_form('post_tag', 'Editor tag'), None),
    ('add-tag-author', 'author', 'POST', '/wp-admin/edit-tags.php', add_form('post_tag', 'Author tag'), None),
    ('delete-tag', 'administrator', 'GET', delete_link('post_tag', 'salt'), None,
     HOME + '/wp-admin/edit-tags.php?taxonomy=post_tag&paged=2'),
    ('delete-tag-no-referer', 'administrator', 'GET', delete_link('post_tag', 'pepper'), None, None),
    ('delete-category-parent', 'administrator', 'GET', delete_link('category', 'alpha'), None,
     HOME + '/wp-admin/edit-tags.php?taxonomy=category'),
    ('delete-default-category', 'administrator', 'GET', delete_link('category', 'default'), None, None),
    ('delete-bad-nonce', 'administrator', 'GET', delete_link('post_tag', 'salt', 'pepper'), None, None),
    ('delete-without-id', 'administrator', 'GET', '/wp-admin/edit-tags.php?action=delete&taxonomy=post_tag', None, None),
    ('delete-tag-editor', 'editor', 'GET', delete_link('post_tag', 'salt'), None, None),
    ('delete-category-with-meta', 'administrator', 'GET', delete_link('category', 'gamma'), None, None),
    ('delete-category-menu-item', 'administrator', 'GET', delete_link('category', 'gamma'), None, None),
    ('bulk-delete-tags-menu-item', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     bulk_form('post_tag', ['salt', 'pepper']), None),
    ('ajax-delete-tag-menu-item', 'administrator', 'POST', AJAX,
     [('action', 'delete-tag'), ('taxonomy', 'post_tag'), ('tag_ID', '{salt}'), ('_wpnonce', '{nonce:delete:salt}')], None),
    ('bulk-delete-tags', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     bulk_form('post_tag', ['salt', 'tag'], extra=[('paged', '2')]), None),
    ('bulk-delete-categories', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     bulk_form('category', ['beta', 'gamma', 'default']), None),
    ('bulk-delete-bad-nonce', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     bulk_form('post_tag', ['salt'], extra=[('_wpnonce', '0123456789')]), None),
    ('bulk-other-action', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     bulk_form('post_tag', ['salt'], action='frob'), None),
    ('bulk-no-action', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     bulk_form('post_tag', ['salt'], action='-1'), None),
    ('edit-category', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('category', 'gamma', [('parent', '{alpha}'), ('slug', 'gamma-moved')]), None),
    ('edit-category-to-top', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('category', 'beta', [('name', 'Beta child')]), None),
    ('edit-category-own-parent', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('category', 'alpha', [('parent', '{alpha}'), ('name', 'Alpha parent')]), None),
    ('edit-category-missing-parent', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('category', 'gamma', [('parent', '9999')]), None),
    ('edit-tag', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('post_tag', 'salt', [('name', "Salt 'n' Pepper"), ('slug', 'salt-n-pepper')]), None),
    ('edit-tag-empty-slug', 'administrator', 'POST', '/wp-admin/edit-tags.php', edit_form('post_tag', 'pepper'), None),
    ('edit-tag-taken-slug', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('post_tag', 'pepper', [('slug', 'wprs-tag')]), None),
    ('edit-tag-empty-name', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('post_tag', 'pepper', [('name', ' ')]), None),
    ('edit-tag-bad-nonce', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('post_tag', 'pepper', [('_wpnonce', '0123456789')]), None),
    ('edit-tag-editor', 'editor', 'POST', '/wp-admin/edit-tags.php', edit_form('post_tag', 'salt'), None),
    ('edit-default-category', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('category', 'default', [('name', 'Renamed default')]), None),
    # admin-ajax.php: the Add form, the row Delete link and Quick Edit as the
    # list screen's scripts send them.
    ('ajax-add-category', 'administrator', 'POST', AJAX, ajax_add('category', 'Ajax child', [('parent', '{alpha}')]), LIST + 'category'),
    ('ajax-add-tag', 'administrator', 'POST', AJAX, ajax_add('post_tag', 'Ajax tag', [('description', 'From <b>Ajax</b>')]), LIST + 'post_tag'),
    ('ajax-add-tag-duplicate', 'administrator', 'POST', AJAX, ajax_add('post_tag', 'Pepper only'), None),
    ('ajax-add-tag-empty-name', 'administrator', 'POST', AJAX, ajax_add('post_tag', ''), None),
    ('ajax-add-bad-nonce', 'administrator', 'POST', AJAX, ajax_add('post_tag', 'Never', [('_wpnonce_add-tag', '0123456789')]), None),
    ('ajax-add-tag-author', 'author', 'POST', AJAX, ajax_add('post_tag', 'Author tag'), LIST + 'post_tag'),
    ('ajax-add-category-author', 'author', 'POST', AJAX, ajax_add('category', 'Author category'), None),
    ('ajax-delete-tag', 'administrator', 'POST', AJAX,
     [('action', 'delete-tag'), ('taxonomy', 'post_tag'), ('tag_ID', '{salt}'), ('_wpnonce', '{nonce:delete:salt}')], LIST + 'post_tag'),
    ('ajax-delete-category', 'administrator', 'POST', AJAX,
     [('action', 'delete-tag'), ('taxonomy', 'category'), ('tag_ID', '{alpha}'), ('_wpnonce', '{nonce:delete:alpha}')], None),
    ('ajax-delete-default', 'administrator', 'POST', AJAX,
     [('action', 'delete-tag'), ('taxonomy', 'category'), ('tag_ID', '{default}'), ('_wpnonce', '{nonce:delete:default}')], None),
    ('ajax-delete-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'delete-tag'), ('taxonomy', 'post_tag'), ('tag_ID', '{salt}'), ('_wpnonce', '{nonce:delete:pepper}')], None),
    ('ajax-delete-editor', 'editor', 'POST', AJAX,
     [('action', 'delete-tag'), ('taxonomy', 'post_tag'), ('tag_ID', '{pepper}'), ('_wpnonce', '{nonce:delete:pepper}')], None),
    ('ajax-inline-save-tag', 'administrator', 'POST', AJAX, inline('post_tag', 'salt', 'Salt and more', 'salt-more'), LIST + 'post_tag'),
    ('ajax-inline-save-child', 'administrator', 'POST', AJAX, inline('category', 'beta', 'Beta renamed', ''), LIST + 'category&paged=2'),
    ('ajax-inline-save-empty-name', 'administrator', 'POST', AJAX, inline('post_tag', 'salt', '', 'salt'), LIST + 'post_tag'),
    ('ajax-inline-save-taken-slug', 'administrator', 'POST', AJAX, inline('post_tag', 'salt', 'Salt', 'pepper-only'), LIST + 'post_tag'),
    ('ajax-inline-save-bad-nonce', 'administrator', 'POST', AJAX,
     inline('post_tag', 'salt', 'X', 'x', [('_inline_edit', '0123456789')]), None),
    ('ajax-inline-save-no-taxonomy', 'administrator', 'POST', AJAX,
     inline('post_tag', 'salt', 'X', 'x', [('taxonomy', 'frob')]), None),
    ('ajax-inline-save-no-id', 'administrator', 'POST', AJAX, inline('post_tag', 'salt', 'X', 'x', [('tax_ID', '0')]), None),
    ('ajax-inline-save-editor', 'editor', 'POST', AJAX, inline('category', 'gamma', 'Gamma by editor', 'gamma-editor'), LIST + 'category'),
    ('add-tag-quotes-backslashes', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('post_tag', 'It\'s "quoted" C:\\dir\\', [('description', 'Path C:\\x and \\\\ two "q" it\'s'), ('slug', 'Q\\uo\'te')]), None),
    ('add-category-backslash-name', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('category', '\\', [('description', '<a href="http://x.test/" rel="nofollow" target="_blank">l\\ink</a>')]), None),
    ('edit-tag-backslashes', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('post_tag', 'quoted', [('name', 'New \\ name "x"'), ('description', 'Still C:\\temp')]), None),
    ('edit-tag-keeps-backslash-description', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     [(k, v) for k, v in edit_form('post_tag', 'quoted', [('name', 'Renamed only')]) if k != 'description'], None),
    ('ajax-add-tag-quotes', 'administrator', 'POST', AJAX, ajax_add('post_tag', 'Ajax "q" it\'s \\'), LIST + 'post_tag'),
    ('ajax-inline-save-backslash-description', 'administrator', 'POST', AJAX,
     inline('post_tag', 'quoted', 'Quick "q" \\', 'quick-q'), LIST + 'post_tag'),
    ('add-category-child-taken-slug', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('category', 'Second beta', [('parent', '{gamma}'), ('slug', 'beta-child')]), None),
    ('add-category-child-same-name', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('category', 'Beta child', [('parent', '{gamma}')]), None),
    ('add-category-grandchild-taken-slug', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('category', 'Deep', [('parent', '{beta}'), ('slug', 'gamma-other')]), None),
    ('edit-category-taken-slug-new-parent', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('category', 'gamma', [('parent', '{alpha}'), ('slug', 'beta-child'), ('name', 'Gamma other')]), None),
    ('edit-category-loop', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('category', 'alpha', [('parent', '{beta}'), ('name', 'Alpha parent')]), None),
    ('add-link-category', 'administrator', 'POST', '/wp-admin/edit-tags.php', add_form('link_category', 'Neighbours'), None),
    ('add-pattern-category', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     add_form('wp_pattern_category', 'Galleries', [('post_type', 'wp_block'), ('_wp_http_referer', '/wp-admin/edit-tags.php?taxonomy=wp_pattern_category&post_type=wp_block')]), None),
    ('delete-link-category', 'administrator', 'GET', delete_link('link_category', 'friends'), None, None),
    ('delete-pattern-category', 'administrator', 'GET', delete_link('wp_pattern_category', 'hero') + '&post_type=wp_block', None, None),
    ('edit-pattern-category', 'administrator', 'POST', '/wp-admin/edit-tags.php',
     edit_form('wp_pattern_category', 'hero', [('name', 'Heroes')]), None),
    ('ajax-add-pattern-category', 'administrator', 'POST', AJAX,
     ajax_add('wp_pattern_category', 'Ajax patterns', [('post_type', 'wp_block')]), LIST + 'wp_pattern_category&post_type=wp_block'),
    ('ajax-inline-save-link-category', 'administrator', 'POST', AJAX, inline('link_category', 'friends', 'Pals', 'pals'), LIST + 'link_category'),
    ('ajax-unknown-action', 'administrator', 'POST', AJAX, [('action', 'frob')], None),
    ('ajax-no-action', 'administrator', 'POST', AJAX, [('taxonomy', 'post_tag')], None),
    ('ajax-get-unknown', 'administrator', 'GET', AJAX + '?action=frob', None, None),
    ('ajax-get-add-tag', 'administrator', 'GET', AJAX + '?action=add-tag', None, None),
]


def resolve(value, data, role):
    """Fill {term} and {nonce:...} placeholders from the program payload."""
    def one(match):
        key = match.group(1)
        if key.startswith('nonce:'):
            return data['nonces'][role][key[6:]]
        return str(data['terms'][key])
    return re.sub(r'\{([a-z:]+)\}', one, value)


# The unit family: read-only views of the theme unit test data (many and
# deeply nested categories, long and escaped names, many tags).
UNIT_SCREENS = [
    ('unit-category', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category'),
    ('unit-category-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&paged=2'),
    ('unit-category-page-3', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&paged=3'),
    ('unit-category-search', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&s=child'),
    ('unit-category-orderby-name', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&orderby=name&order=desc'),
    ('unit-category-orderby-slug-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=category&orderby=slug&paged=2'),
    ('unit-category-editor', 'editor', '/wp-admin/edit-tags.php?taxonomy=category'),
    ('unit-tag', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag'),
    ('unit-tag-page-2', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&paged=2'),
    ('unit-tag-search', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&s=tag'),
    ('unit-tag-orderby-slug', 'administrator', '/wp-admin/edit-tags.php?taxonomy=post_tag&orderby=slug'),
    ('unit-link-category', 'administrator', '/wp-admin/edit-tags.php?taxonomy=link_category'),
    ('unit-posts', 'administrator', '/wp-admin/edit.php'),
    ('unit-posts-category', 'administrator', '/wp-admin/edit.php?category_name=unit-child'),
    ('unit-term-special', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID={special}'),
    ('unit-term-grandchild', 'administrator', '/wp-admin/term.php?taxonomy=category&tag_ID={grandchild}'),
    ('unit-term-tag', 'administrator', '/wp-admin/term.php?taxonomy=post_tag&tag_ID={tag}'),
]


def cases(native, root, local, binary, config, selected, fetch):
    unit = instance.FAMILY == 'unit'
    suites = [suite for suite in ((SCREEN_SUITE,) if unit else (SCREEN_SUITE, WRITE_SUITE))
              if selected is None or selected == suite]
    if not suites:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'terms-fixture-checkpoint.json'
    program_checkpoint = local / 'terms-program-checkpoint.json'
    # The next write program's checkpoint, before step and fixture transfer
    # run in the previous program's compare+restore chain.
    next_checkpoint = local / 'terms-next-checkpoint.json'
    ready = local / 'terms-ready-check.json'
    # Every program starts from the same post-setup state (each restores it),
    # so it is saved once; each program restores a private copy because
    # rest-write-state.php deletes the checkpoint it restores.
    setup_state = local / 'terms-setup-checkpoint.json'
    payload = local / 'terms-contract-private.json'
    admin_payload = local / 'terms-admin-private.json'
    state = local / 'terms-state-check.json'
    php = root / 'harness/php/admin-terms-check.php'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']
    snapshot_php = str(root / 'harness/php/snapshot.php')

    def chain(*steps):
        # One WP-CLI process for several harness scripts (harness/php/chain.php):
        # a WordPress boot less per step.
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode, path=state):
        result = json.loads(path.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('Term screen fixture transfer differs (' + current[0] + ')')
        return result

    def prepare_program_checkpoint(target=program_checkpoint):
        target.unlink(missing_ok=True)
        fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
            shutil.copyfileobj(source, output)

    def oracle(mode):
        native.wp('eval-file', str(php), mode, str(payload))

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state))
        return checked(mode)

    for stale in (payload, admin_payload, setup_state, next_checkpoint, ready):
        stale.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    screen_rows = []
    rows = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload),
                  'unit_' if unit else 'wprs_')
        users = json.loads(admin_payload.read_text())['users']
        oracle('setup')
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
        with (local / 'terms-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Term screen target exited; inspect terms-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Term screen target did not become ready')
            if SCREEN_SUITE in suites:
                current[0] = 'screens'
                prepare_program_checkpoint()
                chain([php, 'unit-screens' if unit else 'screens', payload], [snapshot_php, 'transfer', state])
                checked('transfer')
                data = json.loads(payload.read_text())
                for name, role, path, *settings in (UNIT_SCREENS if unit else SCREENS):
                    path = resolve(path, data, role)
                    cookie = users[role]['cookie']
                    if settings:
                        # A browser whose settings cookie differs from the stored option.
                        cookie = re.sub(r'(wp-settings-\d+=)[^;]*', lambda m: m.group(1) + settings[0], cookie)
                    errors, stable = [], False
                    for _attempt in range(3):
                        errors, stable = send(fetch, base, path, {'Cookie': cookie}, distinct=False,
                                              dump=local / f'edit-tags-{name}' if os.environ.get('WPRS_DUMP') else None)
                        if stable:
                            break
                    screen_rows.append({'id': name, 'passed': stable and not errors, 'errors': errors})
                native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
            data = json.loads(payload.read_text())
            write_programs = PROGRAMS if WRITE_SUITE in suites else []
            # True once the previous program's chain has restored the setup
            # state, run this program's before step on it and transferred the
            # result: what this program's first attempt would run first. Its
            # checkpoint is then already in place (prepared before that chain).
            prepared = False
            for index, (name, role, method, path, form, referer) in enumerate(write_programs):
                current[0] = name
                following = write_programs[index + 1][0] if index + 1 < len(write_programs) else None
                for _attempt in range(3):
                    restored = False
                    try:
                        if prepared:
                            prepared = False
                            data = json.loads(payload.read_text())
                            checked('transfer', ready)
                        else:
                            prepare_program_checkpoint()
                            data['case'] = {'program': name}
                            payload.write_text(json.dumps(data))
                            chain([php, 'before', payload], [snapshot_php, 'transfer', state])
                            data = json.loads(payload.read_text())
                            checked('transfer')
                        headers = {'Cookie': users[role]['cookie']}
                        body = None
                        if form is not None:
                            body = urlencode([(key, resolve(value, data, role)) for key, value in form]).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        if referer:
                            headers['Referer'] = referer
                        errors, stable = send(fetch, base, resolve(path, data, role), headers, method, body,
                                              dump=local / f'term-write-{name}' if os.environ.get('WPRS_DUMP') else None)
                        if stable:
                            steps = [[snapshot_php, 'compare', state], [checkpoint_php, 'restore', program_checkpoint]]
                            if following:
                                # The next program's first attempt, chained:
                                # its checkpoint (the setup state), a cache
                                # flush (the restore bypasses the object
                                # cache), its before step and its transfer.
                                prepare_program_checkpoint(next_checkpoint)
                                data['case'] = {'program': following}
                                payload.write_text(json.dumps(data))
                                steps += [[root / 'harness/php/cache-flush.php'], [php, 'before', payload],
                                          [snapshot_php, 'transfer', ready]]
                            try:
                                chain(*steps)
                            finally:
                                # The restore deletes the checkpoint it applied.
                                restored = not program_checkpoint.exists()
                            if following:
                                next_checkpoint.rename(program_checkpoint)
                                prepared = True
                            after = checked('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
                        if not restored:
                            native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                    if stable:
                        break
                else:
                    errors = [{'field': 'timing', 'diff': 'requests straddled a second boundary three times'}]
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
            admin_payload.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
            setup_state.unlink(missing_ok=True)
            next_checkpoint.unlink(missing_ok=True)
            ready.unlink(missing_ok=True)
    out = []
    if WRITE_SUITE in suites:
        out.append({'id': WRITE_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in rows),
                    'programs': len(rows), 'differences': [row for row in rows if not row['passed']]})
    if SCREEN_SUITE in suites:
        out.append({'id': SCREEN_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in screen_rows),
                    'programs': len(screen_rows), 'differences': [row for row in screen_rows if not row['passed']]})
    return out


def send(fetch, base, path, headers, method='GET', body=None, dump=None, distinct=True, same_second=True):
    """Send the same request to both servers at once; returns (errors, stable).
    `same_second=False` accepts answers that end in a later second (programs
    whose only time-stamped state is aligned before the comparison)."""
    origins = {'reference': instance.reference_base(), 'wprs': base}
    responses = {}
    fixed_clock.step(distinct, same_millisecond=path.partition('?')[0] == '/wp-admin/customize.php')
    started = int(time.time())

    def run(side):
        responses[side] = fetch(origins[side], path, dict(headers), method, body)
    threads = [threading.Thread(target=run, args=(side,)) for side in origins]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if same_second and not fixed_clock.active() and int(time.time()) != started:
        return [], False
    for side in origins:
        if side not in responses:
            raise RuntimeError('Term screen request failed')
        if dump is not None:
            dump.with_suffix(f'.{side}.html').write_text(responses[side]['body'])
    return list(differences(normalized(responses['reference']), normalized(responses['wprs']))), True


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SCREEN_SUITE)
