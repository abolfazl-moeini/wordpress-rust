"""general-template.php template tags against the pinned PHP oracle.

Each suite replays {fn, args} calls on a simulated main query: PHP through
harness/php/theme-tags-check.php, Rust through `wprs query-check --tags`.
Return values and echoed output must match exactly. To cover more functions,
add ops to a suite (or a new suite) below.
"""
import json
import os
import subprocess

PATHS = ['/', '/?p=5', '/?page_id=12', '/?cat=2', '/?tag=wprs-tag', '/?m=202402', '/?m=2024',
         '/?m=20240229', '/?s=Harness', '/?s=%3Cb%3Eq%22x%26y%3C%2Fb%3E', '/?s=', '/?author=1',
         '/?p=999999999', '/?paged=2', '/?feed=rss2', '/?year=2024&monthnum=2', '/?m=2024022',
         '/?m=20241']


# The PHP oracle keeps wp_high_priority_element_flag() and the content media
# count in function statics for the life of its process, so a suite that
# renders images runs on one path only.
SUITE_PATHS = {
    'theme:tags-list-pages': ['/', '/?page_id=12', '/?p=5'],
    'theme:tags-post-content': ['/?p=5', '/?page_id=12', '/'],
    # Attachment content first: once a block post renders, PHP's do_blocks moves
    # wpautop after prepend_attachment for the rest of the process.
    'theme:tags-attachment-content': ['/?attachment_id=28'],
    'theme:tags-revisions': ['/?p=5'],
    'theme:tags-post-template': ['/?p=5', '/?page_id=12', '/', '/?p=999999999'],
    'theme:tags-logo': ['/'],
    'theme:tags-logo-post': ['/?p=5'],
    'theme:tags-logo-page': ['/?page_id=12'],
    'theme:tags-logo-paged': ['/?paged=2'],
}
SUITE_PATHS['theme:tags-post'] = PATHS + ['/?p=5&page=2', '/?page_id=12&page=3', '/?attachment_id=28']


def _op(fn, *args):
    return {'fn': fn, 'args': list(args)}


LOGO_OPS = [
        _op('has_custom_logo'), _op('get_custom_logo'), _op('the_custom_logo'),
        _op('set_theme_mod', 'custom_logo', 28), _op('has_custom_logo'), _op('get_custom_logo'),
        _op('add_theme_support', 'custom-logo', {'unlink-homepage-logo': True}), _op('get_custom_logo'), _op('the_custom_logo'),
        _op('set_theme_mod', 'custom_logo', 29), _op('has_custom_logo'), _op('get_custom_logo'),
        _op('set_theme_mod', 'custom_logo', 34), _op('has_custom_logo'), _op('get_custom_logo'),
        _op('set_theme_mod', 'custom_logo', 5), _op('has_custom_logo'), _op('set_theme_mod', 'custom_logo', 999999), _op('has_custom_logo'),
        _op('remove_theme_mod', 'custom_logo'), _op('has_custom_logo'),
        _op('_wp_render_title_tag'), _op('add_theme_support', 'title-tag'), _op('_wp_render_title_tag'),
        _op('remove_theme_support', 'title-tag'),
        _op('wp_admin_css_uri'), _op('wp_admin_css_uri', 'colors'), _op('wp_admin_css_uri', 'a b/c?d'), _op('wp_admin_css_uri', ''),
        _op('wp_heartbeat_settings', {}), _op('wp_heartbeat_settings', {'interval': 30}), _op('wp_heartbeat_settings', {'ajaxurl': 'x'}),
]

SHOWS = ['', 'name', 'description', 'url', 'wpurl', 'rdf_url', 'rss_url', 'rss2_url', 'atom_url',
         'comments_atom_url', 'comments_rss2_url', 'pingback_url', 'admin_email', 'charset',
         'html_type', 'version', 'language', 'text_direction', 'home', 'siteurl', 'bogus']

SUITES = {
    'theme:tags-list-pages': ([
        _op('wp_list_pages'), _op('wp_list_pages', {'echo': 0}), _op('wp_list_pages', {'echo': 0, 'title_li': ''}),
        _op('wp_list_pages', {'echo': 0, 'depth': 1}), _op('wp_list_pages', {'echo': 0, 'depth': -1, 'title_li': 'All'}),
        _op('wp_list_pages', {'echo': 0, 'depth': 2, 'item_spacing': 'discard'}), _op('wp_list_pages', {'echo': 0, 'item_spacing': 'bogus'}),
        _op('wp_list_pages', {'echo': 0, 'show_date': 'created'}), _op('wp_list_pages', {'echo': 0, 'show_date': 'modified', 'date_format': 'Y-m-d'}),
        _op('wp_list_pages', {'echo': 0, 'link_before': '<span>', 'link_after': '</span>'}), _op('wp_list_pages', {'echo': 0, 'sort_column': 'post_title'}),
        _op('wp_list_pages', {'echo': 0, 'exclude': '2, x3'}), _op('wp_list_pages', {'echo': 0, 'child_of': 2}),
        _op('wp_list_pages', {'echo': 0, 'authors': '1'}), _op('wp_list_pages', 'echo=0&title_li=&sort_column=ID'),
        _op('wp_list_pages', {'echo': 0, 'post_status': 'publish,private'}),
        _op('wp_dropdown_pages'), _op('wp_dropdown_pages', {'echo': 0}), _op('wp_dropdown_pages', {'echo': 0, 'selected': 12, 'depth': 1}),
        _op('wp_dropdown_pages', {'echo': 0, 'name': 'p', 'class': 'c x', 'show_option_none': 'None', 'option_none_value': '0', 'show_option_no_change': 'Same'}),
        _op('wp_dropdown_pages', {'echo': 0, 'value_field': 'post_name', 'depth': -1}), _op('wp_dropdown_pages', {'echo': 0, 'value_field': 'nope', 'child_of': 2}),
        _op('wp_dropdown_pages', {'echo': 0, 'post_type': 'post'}),
        _op('wp_page_menu'), _op('wp_page_menu', {'echo': False}), _op('wp_page_menu', {'echo': False, 'show_home': True}),
        _op('wp_page_menu', {'echo': False, 'show_home': 'Start', 'menu_id': 'm', 'menu_class': 'a b', 'container': 'nav'}),
        _op('wp_page_menu', {'echo': False, 'item_spacing': 'preserve', 'fallback_cb': 'wp_page_menu', 'container': ''}),
        _op('wp_page_menu', {'echo': False, 'before': '<ol>', 'after': '</ol>', 'link_before': '[', 'link_after': ']', 'show_home': 1}),
        _op('wp_page_menu', {'echo': False, 'exclude': '2', 'show_home': '1'}),
    ], False),
    # Avatars carry PHP's per-process loading-optimization count: one path.
    # Only fixture posts with fixed dates: human_time_diff reads the clock.
    'theme:tags-revisions': ([
        *[_op('wp_post_revision_title_expanded', i) for i in (5, 12, 4, 6, 7, 8, 9, 10, 11, 13, 14, 15, 28, 999999)], _op('wp_post_revision_title_expanded', 5, False), *[_op('wp_list_post_revisions', i) for i in (5, 12, 1, 4, 999999)], _op('wp_list_post_revisions', 5, 'revision'), _op('wp_list_post_revisions', 5, 'autosave'), _op('wp_list_post_revisions'), _op('add_filter', 'wp_post_revision_title_expanded', '__return_empty_string'), _op('wp_post_revision_title_expanded', 5), _op('remove_filter', 'wp_post_revision_title_expanded', '__return_empty_string'),
    ], False),
    'theme:tags-attachment-content': ([
        _op('get_the_content'), _op('the_content'),
        _op('add_filter', 'prepend_attachment', '__return_empty_string'), _op('the_content'),
        _op('remove_filter', 'prepend_attachment', '__return_empty_string'), _op('the_excerpt'),
    ], False),
    'theme:tags-post-content': ([
        _op('_wp_link_page', 1), _op('_wp_link_page', 2), _op('_wp_link_page', 7),
        _op('body_class'), _op('post_class'), _op('add_filter', 'post_class_taxonomies', '__return_empty_array'), _op('post_class'),
        _op('remove_filter', 'post_class_taxonomies', '__return_empty_array'), _op('post_class'), _op('get_the_content'), _op('the_content'), _op('the_excerpt'), _op('wp_link_pages'),
    ], True),
    'theme:tags-post-template': ([
        _op('get_the_ID'), _op('the_ID'), _op('the_title'), _op('the_title', '<h1>', '</h1>'), _op('the_title', '[', ']', False),
        _op('the_title_attribute'), _op('the_title_attribute', {'before': '<b>A ', 'after': ' &"q"', 'echo': False}),
        _op('the_title_attribute', 'echo=0&before=x'), _op('the_title_attribute', {'post': 12, 'echo': False}),
        _op('the_title_attribute', {'post': 999999, 'echo': False}), _op('has_excerpt'), _op('has_excerpt', 5), _op('has_excerpt', 12),
        _op('has_post_parent'), _op('has_post_parent', 12), _op('has_post_parent', 0), _op('get_page_template_slug'),
        _op('get_page_template_slug', 12), _op('get_page_template_slug', 999999), _op('post_custom', 'nope'), _op('post_custom', '_edit_lock'),
        _op('the_meta'), *[_op('wp_get_attachment_link', i) for i in (28, 29, 34, 5, 999999, 0)], _op('wp_get_attachment_link', 28, 'full'),
        _op('wp_get_attachment_link', 28, 'none'), _op('wp_get_attachment_link', 28, 'medium', True), _op('wp_get_attachment_link', 29, 'thumbnail', False, False, 'Text'),
        _op('the_attachment_link', 28), _op('the_attachment_link', 29, True), _op('the_attachment_link', 34, False, False, True), *[_op('wp_post_revision_title', i) for i in (5, 12, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 13, 14, 15, 999999)], _op('wp_post_revision_title', 5, False), _op('get_the_guid'), *[_op('get_the_guid', i) for i in (5, 12, 28, 999999)],
        _op('add_filter', 'get_the_guid', '__return_empty_string'), _op('get_the_guid', 5), _op('remove_filter', 'get_the_guid', '__return_empty_string'),
        _op('post_custom', 'wprs_structured'), _op('post_custom', 'wprs_json_string'),
    ], True),
    'theme:tags-bloginfo': ([
        *[_op('get_bloginfo', show) for show in SHOWS],
        *[_op('get_bloginfo', show, 'display') for show in SHOWS],
        *[_op('bloginfo', show) for show in SHOWS],
    ], False),
    'theme:tags-language': ([
        _op('get_language_attributes'), _op('get_language_attributes', 'html'),
        _op('get_language_attributes', 'xhtml'), _op('get_language_attributes', 'other'),
        _op('language_attributes'), _op('language_attributes', 'xhtml'),
    ], False),
    'theme:tags-search': ([
        _op('get_search_query'), _op('get_search_query', False), _op('get_search_query', True),
        _op('the_search_query'),
    ], False),
    'theme:tags-titles': ([
        _op('single_post_title'), _op('single_post_title', '[', False), _op('single_post_title', '>> ', True),
        _op('single_term_title'), _op('single_term_title', 'T: ', False), _op('single_cat_title', 'C: ', False),
        _op('single_tag_title', '', False), _op('single_cat_title', '<i>'),
        _op('single_month_title'), _op('single_month_title', ' ', False), _op('single_month_title', '-', True),
        _op('get_the_archive_title'), _op('the_archive_title'), _op('the_archive_title', '<h1>', '</h1>'),
        _op('get_the_archive_description'), _op('the_archive_description'),
        _op('the_archive_description', '<div>', '</div>'),
    ], False),
    'theme:tags-titles2': ([
        _op('wp_title'), _op('wp_title', '|', False), _op('wp_title', '|', False, 'right'), _op('wp_title', '', False),
        _op('wp_title', ' - ', True, 'right'), _op('wp_title', 'x', False, 'bogus'), _op('wp_title', '&raquo;', True, 'left'),
        _op('post_type_archive_title'), _op('post_type_archive_title', 'P: ', False), _op('get_the_post_type_description'),
    ], False),
    'theme:tags-datetime': ([
        _op('get_the_date'), _op('get_the_date', 'Y-m-d'), _op('get_the_date', 'l, F jS, Y \\a\\t g:i a'),
        _op('get_the_date', '0'), _op('get_the_date', '', 1), _op('get_the_date', 'c', 5), _op('get_the_date', 'Y', 999999),
        _op('get_the_time'), _op('get_the_time', 'H:i:s'), _op('get_the_time', 'U'), _op('get_the_time', '', 5),
        _op('get_the_modified_date'), _op('get_the_modified_date', 'Y-m-d H:i'), _op('get_the_modified_date', 'Y', 999999),
        _op('get_the_modified_time'), _op('get_the_modified_time', 'g:i A', 5),
        _op('get_post_time'), _op('get_post_time', 'Y-m-d'), _op('get_post_time', 'G'), _op('get_post_time', 'U', True),
        _op('get_post_time', 'Y-m-d H:i:s', True), _op('get_post_time', 'D, d M Y', False, 5, True),
        _op('get_post_time', 'U', False, 999999),
        _op('get_post_modified_time'), _op('get_post_modified_time', 'U', True), _op('get_post_modified_time', 'Y-m-d H:i:s', True, 5),
        _op('get_post_modified_time', 'G', False, 5),
        _op('get_post_timestamp'), _op('get_post_timestamp', 5), _op('get_post_timestamp', 5, 'modified'),
        _op('get_post_timestamp', 999999),
        _op('get_post_datetime'), _op('get_post_datetime', 5), _op('get_post_datetime', 5, 'modified', 'gmt'),
        _op('get_post_datetime', 5, 'date', 'gmt'), _op('get_post_datetime', 999999),
        _op('the_time'), _op('the_time', 'H:i'), _op('the_modified_time'), _op('the_modified_time', 'g:i a'),
        _op('the_modified_date'), _op('the_modified_date', 'Y', '<p>', '</p>'), _op('the_modified_date', 'Y', '[', ']', False),
        _op('the_date_xml'), _op('the_weekday'),
    ], False),
    'theme:tags-datetime2': ([
        _op('the_date'), _op('the_date'), _op('the_date', 'Y-m-d', '<p>', '</p>'), _op('the_date', 'l, F jS', '[', ']', False),
        _op('the_weekday_date'), _op('the_weekday_date', '<b>', '</b>'), _op('the_weekday_date'),
    ], True),
    'theme:tags-logo': (LOGO_OPS, False),
    'theme:tags-logo-post': (LOGO_OPS, False),
    'theme:tags-logo-page': (LOGO_OPS, False),
    'theme:tags-logo-paged': (LOGO_OPS, False),
    'theme:tags-title-tag-bare': ([
        _op('force_theme_support', 'title-tag'), _op('_wp_render_title_tag'),
    ], False),
    'theme:tags-site': ([
        _op('wp_registration_url'), _op('wp_register'), _op('wp_register', '<p>', '</p>', False),
        _op('get_the_generator'), _op('get_the_generator', 'html'), _op('get_the_generator', 'xhtml'),
        _op('get_the_generator', 'atom'), _op('get_the_generator', 'rss2'), _op('get_the_generator', 'rdf'),
        _op('get_the_generator', 'comment'), _op('the_generator', 'html'), _op('the_generator', 'comment'),
        _op('has_site_icon'), _op('site_icon_url'), _op('site_icon_url', 32),
        _op('get_search_form'), _op('get_search_form', {'echo': False}),
        _op('get_search_form', {'echo': True, 'aria_label': 'Site <search>'}),
        _op('get_search_form', {'echo': False, 'aria_label': 'Find'}),
    ], False),
    'theme:tags-post': ([
        _op('get_the_ID'), _op('the_ID'),
        _op('the_title'), _op('the_title', '<h1>', '</h1>'), _op('the_title', '[', ']', False), _op('the_title', '', '', 0),
        _op('the_title_attribute'), _op('the_title_attribute', {'before': '<b>A', 'after': '"z</b>'}),
        _op('the_title_attribute', {'echo': False}), _op('the_title_attribute', {'post': 5, 'echo': 0}),
        _op('the_title_attribute', {'post': 999999, 'echo': 0}), _op('the_title_attribute', {'post': 12}),
        *[_op(fn, post) for fn in ('get_the_guid', 'has_excerpt', 'has_post_parent', 'get_page_template_slug')
          for post in (0, None, 1, 5, 12, 14, 28, 999999, '5')],
        _op('get_the_guid'), _op('has_excerpt'), _op('has_post_parent'), _op('get_page_template_slug'),
        *[_op('is_page_template', t) for t in ('', 'default', 'page-no-title', 'x.php', ['default'], ['x', 'page-no-title'], [], 0)],
        _op('is_page_template'),
        *[_op('post_custom', k) for k in ('', '_edit_lock', '_wp_page_template', '_thumbnail_id', 'nope', '_edit_last',
                                          '_wp_attachment_metadata', 'footnotes')],
        _op('wp_link_pages'), _op('wp_link_pages', {'echo': 0}), _op('wp_link_pages', {'next_or_number': 'next'}),
        _op('wp_link_pages', {'before': '<nav>', 'after': '</nav>', 'link_before': '<i>', 'link_after': '</i>', 'separator': '|',
                              'pagelink': 'P%', 'echo': 0}),
    ], True),
    'theme:tags-archives': ([
        _op('get_calendar', {'initial': True, 'display': False}),
        *[_op('wp_get_archives', {'type': kind, 'format': fmt, 'show_post_count': count, 'echo': 0})
          for kind in ('monthly', 'yearly', 'daily', 'weekly', 'postbypost')
          for fmt in ('html', 'option', 'link', 'custom')
          for count in (0, 1)],
    ], False),
}


# Comment tags run once per fixture comment with that comment as the global $comment.
COMMENT_IDS = list(range(1, 11))
COMMENT_OPS = [
    _op('get_comment_ID'), _op('comment_ID'),
    *[_op(fn, cid) for fn in ('get_comment_author_IP', 'comment_author_IP', 'get_comment_author_email',
                              'comment_author_email', 'comment_author_url', 'comment_author',
                              'get_comment_author_link', 'comment_author_link') for cid in (0, 1, 3, 6)],
    *[_op(fn, *args) for fn in ('get_comment_author_email_link', 'comment_author_email_link',
                                'get_comment_author_url_link', 'comment_author_url_link')
      for args in ((), ('Mail <me>',), ('', '[', ']'), ('Go', '<p>', '</p>'), ('http://www.example.com/', '', ''),
                   ('http://example.com/', '', ''), ('0', '', ''), ('x', '', '', 1), ('', '', '', 3), ('', '', '', 6))],
    _op('comment_type'), _op('comment_type', 'C', 'T', 'P'), _op('comment_type', False, 'T', False),
    _op('comment_type', '<b>c</b>'),
    _op('comment_date'), _op('comment_date', 'Y-m-d'), _op('comment_date', 'l, F jS, Y \\a\\t g:i a'),
    _op('comment_date', 'c', 1), _op('comment_date', 'H:i:s', 6),
    *[_op('pings_open', post) for post in (1, 5, 11, 14, 999999)], _op('pings_open'),
    _op('comment_text'), _op('comment_text', 1), _op('comment_text', 0, {}), _op('comment_text', 3, {'x': 'y'}),
    _op('comment_time'), _op('comment_time', 'H:i'), _op('comment_time', 'g:i a', 1), _op('comment_time', 'c', 6),
    _op('comment_time', '\\T\\i\\m\\e: s', 3),
    *[_op('get_comments_link', post) for post in (0, 1, 5, 11, 14)], _op('comments_link'),
    *[_op(fn, *args) for fn in ('get_comments_number_text', 'comments_number')
      for args in ((), (False, False, False, 1), (False, False, False, 5), (False, False, False, 11),
                   ('none', 'one', '% many', 1), ('none', 'one', '% many', 5), ('<b>0</b>', '<i>1</i>', 'x % y %', 5),
                   ('none', 'one', False, 5), (False, False, '%', 5), ('', '', '', 11))],
    _op('comment_reply_link'),
    _op('comment_reply_link', {'depth': 1, 'max_depth': 5}, 3), _op('comment_reply_link', {'depth': 2, 'max_depth': 2}, 3),
    _op('comment_reply_link', {'depth': 1, 'max_depth': 3, 'before': '<p>', 'after': '</p>', 'add_below': 'div-comment'}, 1),
    _op('comment_reply_link', {'depth': 1, 'max_depth': 3}, 6), _op('comment_reply_link', {'depth': 1, 'max_depth': 3}, 4),
    _op('trackback_rdf'),
    *[_op('comments_popup_link', *args) for args in ((), (False, False, False, 'css-class'), ('Z', 'O', 'M %', ''),
                                                      ('Z', 'O', 'M %', 'a<b'), (False, False, False, '', 'Off'),
                                                      ('Z <b>', False, '% things', 'c', 'N'))],
    _op('get_trackback_url'), _op('trackback_url'),
    *[_op('get_comment_id_fields', post) for post in (None, 1, 5, 14)], _op('comment_id_fields'),
    _op('get_cancel_comment_reply_link'), _op('get_cancel_comment_reply_link', 'Cancel <b>it</b>'),
    _op('get_cancel_comment_reply_link', '0'), _op('get_cancel_comment_reply_link', '', 5), _op('cancel_comment_reply_link'),
    _op('cancel_comment_reply_link', 'Nope'),
    *[_op(fn, *args) for fn in ('get_post_reply_link', 'post_reply_link')
      for args in ((), ({},), ({'reply_text': 'Say <b>hi</b>'}, 5), ({'before': '<p>', 'after': '</p>', 'respond_id': 'r', 'add_below': 'b'}, 1),
                   ({}, 11), ({}, 14), ({'login_text': 'x'}, 1))],
]


def _comment_type_ops():
    import itertools
    import random
    rng = random.Random(20261126)
    batch = [{'fn': 'batch', 'lock': lock, 'finished': finished, 'empty': empty, 'size': size, 'scheduled': scheduled,
              **({'lock_value': 0} if lock == 'zero' else {})}
             for lock, finished, empty, size, scheduled in itertools.product(
                 [None, 10, 7200, 'zero'], [False, True], [0, 1, 3], [None, 1, 2, 0, -1], [None, 30, 120, 3000])]
    rng.shuffle(batch)
    for sc in batch:
        if sc['lock'] == 'zero':
            sc['lock'] = 5
    check = [{'fn': 'check', 'finished': finished, 'scheduled': scheduled}
             for finished in (False, True) for scheduled in (None, 30, 3000)]
    return [_op('wprs_comment_type_batch', sc) for sc in batch[:90] + check]


COMMENT_TYPE_OPS = _comment_type_ops()
DB_OPS = [
    *[_op('get_comment_count', post) for post in (0, 1, 5, 11, 14, 999999)],
    *[_op('get_approved_comments', post) for post in (0, 1, 5, 11, 14, 999999)],
    _op('get_approved_comments', 5, {'order': 'DESC'}), _op('get_approved_comments', 5, {'number': 2}),
    _op('get_approved_comments', 5, {'number': 2, 'offset': 1, 'order': 'desc'}),
    *[_op('get_lastcommentmodified', tz) for tz in ('server', 'gmt', 'blog', 'GMT', 'Blog', 'bogus', '')],
    _op('get_lastcommentmodified'),
    *[_op('wprs_wp_comment_magic', cid, ['post_author', 'post_date', 'post_content', 'post_title', 'post_excerpt', 'post_status',
                                         'comment_status', 'ping_status', 'post_name', 'to_ping', 'pinged', 'post_parent', 'guid',
                                         'menu_order', 'post_type', 'post_mime_type', 'comment_count', 'children', 'bogus', 'post_ID'])
      for cid in (1, 2, 3, 4, 5, 0, -5, 999999, '2abc')],
]


LIST_ARGS = [
    {}, {'style': 'ol'}, {'style': 'div'}, {'format': 'xhtml'}, {'format': 'xhtml', 'style': 'div'}, {'format': 'html5', 'style': 'div'},
    {'avatar_size': 0}, {'avatar_size': 48, 'style': 'ol', 'short_ping': True}, {'short_ping': True, 'format': 'xhtml'},
    {'type': 'comment'}, {'type': 'pings'}, {'type': 'pingback', 'short_ping': True}, {'type': 'trackback'}, {'type': 'none'},
    {'max_depth': 1}, {'max_depth': 2}, {'max_depth': 3, 'format': 'xhtml'}, {'max_depth': 0}, {'max_depth': -1}, {'max_depth': '4'},
    {'page': 1, 'per_page': 2}, {'page': 2, 'per_page': 2}, {'page': 3, 'per_page': 3}, {'page': 9, 'per_page': 2},
    {'per_page': 4}, {'per_page': 0}, {'page': 2}, {'reverse_top_level': True}, {'reverse_top_level': False},
    {'reverse_children': True}, {'reverse_top_level': True, 'page': 2, 'per_page': 3}, {'max_depth': -1, 'page': 2, 'per_page': 3},
    {'max_depth': -1, 'reverse_top_level': True, 'per_page': 4, 'page': 1}, {'echo': False}, {'echo': False, 'style': 'ol'},
    {'echo': 0, 'format': 'xhtml'}, {'style': 'ol', 'max_depth': 2, 'reverse_children': 1},
]
LIST_OPS = [_op('wprs_list_comments', args, post) for post in (1, 5) for args in LIST_ARGS] + [
    _op('wprs_list_comments', {}, 11), _op('wprs_list_comments', {}, 14), _op('wprs_list_comments', {'type': 'pings'}, 5)]


WIDGET_CLASSES = {'search': 'WP_Widget_Search', 'archives': 'WP_Widget_Archives', 'meta': 'WP_Widget_Meta',
                  'recent-posts': 'WP_Widget_Recent_Posts', 'recent-comments': 'WP_Widget_Recent_Comments',
                  'tag_cloud': 'WP_Widget_Tag_Cloud', 'calendar': 'WP_Widget_Calendar', 'categories': 'WP_Widget_Categories',
                  'nav_menu': 'WP_Nav_Menu_Widget', 'pages': 'WP_Widget_Pages', 'text': 'WP_Widget_Text',
                  'custom_html': 'WP_Widget_Custom_HTML'}
WIDGET_INSTANCES = {
    'search': [{}, {'title': 'Find <b>it</b>'}],
    'archives': [{}, {'title': 'Old', 'count': 1}, {'dropdown': 1, 'count': 1}],
    'meta': [{}, {'title': 'M & m'}],
    'recent-posts': [{}, {'number': 2, 'show_date': True, 'title': 'New'}, {'number': 0}],
    'recent-comments': [{}, {'number': 2, 'title': 'Talk'}, {'number': -1}],
    'tag_cloud': [{}, {'title': 'Tags', 'count': 1}, {'taxonomy': 'post_tag'}],
    'calendar': [{}, {'title': 'Cal'}],
    'categories': [{}, {'count': 1, 'hierarchical': 1}, {'dropdown': 1, 'title': 'Cats'}],
    'nav_menu': [{}, {'title': 'Menu', 'nav_menu': 999}],
    'pages': [{}, {'sortby': 'post_title', 'exclude': '2, 3', 'title': 'P'}, {'sortby': 'ID'}],
    'text': [{}, {'title': 'T', 'text': 'Hello <em>there</em>', 'filter': True}, {'text': 'Plain line\nnext', 'visual': True}],
    'custom_html': [{}, {'title': 'H', 'content': '<p>raw <script>x</script></p>'}],
}
WIDGET_UPDATES = [
    ({'title': ' A <b>b</b> '}, {}), ({'title': 'x', 'count': '1', 'dropdown': 0, 'hierarchical': 'on'}, {'keep': 1}),
    ({'title': 'n', 'number': '7', 'show_date': '1'}, {}), ({'number': 'abc', 'title': ''}, {'title': 'old'}),
    ({'title': 'p', 'sortby': 'menu_order', 'exclude': '1,2'}, {}), ({'sortby': 'bogus', 'exclude': ' 4 '}, {}),
    ({'title': 't', 'taxonomy': 'post_tag', 'count': 1}, {}), ({'nav_menu': '12', 'title': 'Nav'}, {}),
    ({'title': 'T', 'text': '<p>Hi <script>x</script></p>', 'filter': 'content', 'visual': '1'}, {}),
    ({'title': 'C', 'content': '<b>bold</b><script>x</script>'}, {}),
]
# Media rendering refuses in wprs.
MEDIA_OPS = [
    _op('wprs_widget_update', 'block', {'content': '<p>x</p><script>y</script>'}, {}),
    _op('wprs_widget_update', 'block', {'content': ''}, {'content': 'old', 'other': 1}),
    _op('wprs_the_widget', 'WP_Widget_Block', {'content': '<!-- wp:paragraph --><p>Block <b>text</b></p><!-- /wp:paragraph -->'}),
    _op('wprs_the_widget', 'WP_Widget_Block', {}),
    _op('wprs_the_widget', 'WP_Widget_Block', {'content': '<p>raw</p>'}),
    _op('wprs_widget_form', 'block', 3, {'content': '<p>a & "b"</p>'}), _op('wprs_widget_form', 'block', 4, {}),
    _op('wprs_the_widget', 'WP_Widget_Media_Image', {}),
    _op('wprs_the_widget', 'WP_Widget_Media_Gallery', {'ids': [], 'title': 'G'}),
    _op('wprs_widget_update', 'media_image', {'url': 'http://example.org/a.png', 'size': 'medium', 'title': 'T <b>x</b>', 'link_type': 'custom'}, {}),
    _op('wprs_widget_update', 'media_audio', {'url': 'javascript:alert(1)', 'loop': '1'}, {}),
    _op('wprs_widget_update', 'media_video', {'url': 'http://example.org/v.mp4', 'preload': 'auto'}, {}),
    _op('wprs_widget_update', 'media_gallery', {'ids': '1,2', 'columns': '4', 'title': 'G'}, {}),
]
WIDGET_OPS = (
    [_op('wprs_the_widget', WIDGET_CLASSES[base], inst) for base, insts in WIDGET_INSTANCES.items() for inst in insts]
    # The text widget's form (rich editing) refuses in wprs.
    + [_op('wprs_widget_form', base, number, inst) for base, insts in WIDGET_INSTANCES.items() if base != 'text'
       for inst in insts[:2] for number in (2, 5)]
    + [_op('wprs_widget_update', base, new, old) for base in WIDGET_CLASSES if base != 'custom_html'
       for new, old in WIDGET_UPDATES]
    + [_op('wprs_widget_update', 'custom_html', {'title': t, 'content': c}, old)
       for t, c, old in ((' A <b>b</b> ', '<p>x</p>', {}), ('x', '<script>y</script><em onclick="z">e</em>', {'keep': 1}), ('', '', {'title': 'o'}))]
)


def cases(native, root, local, binary, config, selected):
    out = []
    for suite, (ops, the_post) in SUITES.items():
        if selected is not None and selected != suite:
            continue
        out.append(_run(native, root, local, binary, config, suite, ops, the_post))
    if selected is None or selected == 'theme:tags-comment-db':
        out.append(_run(native, root, local, binary, config, 'theme:tags-comment-db', DB_OPS, False,
                        [{'path': '/', 'ops': DB_OPS, 'the_post': False}]))
    if selected is None or selected == 'theme:tags-comment-type':
        out.append(_run(native, root, local, binary, config, 'theme:tags-comment-type', COMMENT_TYPE_OPS, False,
                        [{'path': '/', 'ops': COMMENT_TYPE_OPS, 'the_post': False}]))
    if selected is None or selected == 'theme:tags-pings':
        out.append(_run_pings(native, root, local, binary, config))
    if selected is None or selected == 'theme:tags-customize':
        items = [{'path': '/', 'ops': CUSTOMIZE_OPS, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-customize', CUSTOMIZE_OPS, False, items))
    if selected is None or selected == 'theme:tags-feed-hooks':
        items = [
            {'path': '/?p=5', 'ops': FEED_HOOK_OPS[:1], 'the_post': False},
            {'path': '/?p=5', 'ops': FEED_HOOK_OPS[1:], 'the_post': True, 'comment': 1},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-feed-hooks', FEED_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-formatting-hooks':
        items = [{'path': '/?p=1', 'ops': FORMATTING_HOOK_OPS, 'the_post': True}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-formatting-hooks', FORMATTING_HOOK_OPS, True, items))
    if selected is None or selected == 'theme:tags-cron-hooks':
        items = [{'path': '/', 'ops': CRON_HOOK_OPS, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-cron-hooks', CRON_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-post-template-hooks':
        items = [{'path': '/', 'ops': POST_TEMPLATE_HOOK_OPS, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-post-template-hooks', POST_TEMPLATE_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-general-template-hooks':
        items = [
            {'path': '/?p=5', 'ops': GENERAL_TEMPLATE_HOOK_OPS[:2], 'the_post': True},
            {'path': '/?s=Harness', 'ops': GENERAL_TEMPLATE_HOOK_OPS[2:3], 'the_post': False},
            {'path': '/', 'ops': GENERAL_TEMPLATE_HOOK_OPS[3:], 'the_post': False},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-general-template-hooks', GENERAL_TEMPLATE_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-link-template-hooks':
        items = [
            {'path': '/', 'ops': LINK_TEMPLATE_HOOK_OPS[:1] + LINK_TEMPLATE_HOOK_OPS[2:3], 'the_post': False},
            {'path': '/?p=5', 'ops': LINK_TEMPLATE_HOOK_OPS[1:2] + LINK_TEMPLATE_HOOK_OPS[4:5], 'the_post': True, 'comment': 1},
            {'path': '/?paged=2', 'ops': LINK_TEMPLATE_HOOK_OPS[3:4], 'the_post': False},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-link-template-hooks', LINK_TEMPLATE_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-comment-template-hooks':
        items = [
            {'path': '/?p=1', 'ops': COMMENT_TEMPLATE_HOOK_OPS, 'the_post': True, 'comment': 1},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-comment-template-hooks', COMMENT_TEMPLATE_HOOK_OPS, True, items))
    if selected is None or selected == 'theme:tags-theme-hooks':
        items = [
            {'path': '/', 'ops': THEME_HOOK_OPS, 'the_post': False},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-theme-hooks', THEME_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-functions-hooks':
        items = [
            {'path': '/', 'ops': FUNCTIONS_HOOK_OPS, 'the_post': False},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-functions-hooks', FUNCTIONS_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-script-loader-hooks':
        items = [
            {'path': '/', 'ops': SCRIPT_LOADER_HOOK_OPS, 'the_post': False},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-script-loader-hooks', SCRIPT_LOADER_HOOK_OPS, False, items))
    if selected is None or selected == 'theme:tags-xmlrpc-hooks':
        import instance
        admin_pw = json.loads((instance.SHARED / 'credentials.json').read_text())['admin_password']
        ops = [
            _op('wprs_xmlrpc_server_hooks', {'op': 'xr_enable_and_defaults', 'pw': admin_pw}),
            _op('wprs_xmlrpc_server_hooks', {'op': 'xr_comments_and_media', 'pw': admin_pw}),
            _op('wprs_xmlrpc_server_hooks', {'op': 'xr_posts_and_terms_success', 'pw': admin_pw}),
            _op('wprs_xmlrpc_server_hooks', {'op': 'xr_pingback_hooks', 'pw': admin_pw}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-xmlrpc-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-load-adminbar-theme-hooks':
        import instance
        ops = [
            _op('wprs_load_adminbar_theme_hooks', {'op': 'load_hooks_and_fns'}),
            _op('wprs_load_adminbar_theme_hooks', {'op': 'admin_bar_hooks'}),
            _op('wprs_load_adminbar_theme_hooks', {'op': 'wp_theme_hooks', 'wp_root': str(instance.SHARED / 'wordpress')}),
        ]
        items = [
            {'path': '/', 'ops': ops, 'the_post': False},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-load-adminbar-theme-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-http-ability-hooks':
        from http.server import BaseHTTPRequestHandler, HTTPServer
        import threading

        class _LoopbackHandler(BaseHTTPRequestHandler):
            protocol_version = 'HTTP/1.1'
            def log_message(self, fmt, *args): pass
            def do_GET(self):
                body = b'wprs-http-ok'
                self.send_response(200)
                self.send_header('Content-Length', str(len(body)))
                self.send_header('Connection', 'close')
                self.end_headers()
                self.wfile.write(body)

        srv = HTTPServer(('127.0.0.1', 0), _LoopbackHandler)
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            url = f'http://127.0.0.1:{srv.server_address[1]}/probe'
            ops = [
                _op('wprs_http_ability_hooks', {'op': 'http_hooks', 'url': url}),
                _op('wprs_http_ability_hooks', {'op': 'ability_hooks'}),
            ]
            items = [{'path': '/', 'ops': ops, 'the_post': False}]
            out.append(_run(native, root, local, binary, config, 'theme:tags-http-ability-hooks', ops, False, items))
        finally:
            srv.shutdown()
            srv.server_close()
    if selected is None or selected == 'theme:tags-block-hooks':
        ops = [
            _op('wprs_block_hooks', {'op': 'blocks_php_hooks'}),
            _op('wprs_block_hooks', {'op': 'wp_block_hooks'}),
            _op('wprs_block_hooks', {'op': 'block_template_utils_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-block-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-editor-hooks':
        ops = [
            _op('wprs_editor_hooks', {'op': 'block_editor_hooks'}),
            _op('wprs_editor_hooks', {'op': 'wp_editor_full_hooks'}),
            _op('wprs_editor_hooks', {'op': 'wp_editor_teeny_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-editor-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-pluggable-cq-hooks':
        ops = [
            _op('wprs_pluggable_cq_hooks', {'op': 'pluggable_auth_redirect_hooks'}),
            _op('wprs_pluggable_cq_hooks', {'op': 'pluggable_mail_avatar_hooks'}),
            _op('wprs_pluggable_cq_hooks', {'op': 'comment_query_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-pluggable-cq-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-feed-tpl-http-loader-hooks':
        posts_ops = [
            _op('wprs_feed_tpl_http_loader_hooks', {'op': 'feed_posts_template_hooks'}),
            _op('wprs_feed_tpl_http_loader_hooks', {'op': 'http_php_hooks'}),
            _op('wprs_feed_tpl_http_loader_hooks', {'op': 'template_loader_hooks'}),
        ]
        comments_ops = [
            _op('wprs_feed_tpl_http_loader_hooks', {'op': 'feed_comments_template_hooks'}),
        ]
        items = [
            {'path': '/?feed=rss2', 'ops': posts_ops, 'the_post': False},
            {'path': '/?feed=comments-rss2', 'ops': comments_ops, 'the_post': False},
        ]
        out.append(_run(native, root, local, binary, config, 'theme:tags-feed-tpl-http-loader-hooks', posts_ops + comments_ops, False, items))
    if selected is None or selected == 'theme:tags-comment-php-hooks':
        ops = [
            _op('wprs_comment_php_hooks', {'op': 'comment_check_cookie_count_hooks'}),
            _op('wprs_comment_php_hooks', {'op': 'comment_allow_page_ping_anon_hooks'}),
            _op('wprs_comment_php_hooks', {'op': 'comment_crud_lifecycle_hooks'}),
            _op('wprs_comment_php_hooks', {'op': 'comment_submission_guard_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-comment-php-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-rest-api-hooks':
        ops = [
            _op('wprs_rest_api_hooks', {'op': 'rest_server_and_api_hooks'}),
            _op('wprs_rest_api_hooks', {'op': 'rest_comments_controller_hooks'}),
            _op('wprs_rest_api_hooks', {'op': 'rest_users_and_posts_controller_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-rest-api-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-widget-wp-hooks':
        ops = [
            _op('wprs_widget_wp_hooks', {'op': 'wp_and_widget_base_hooks'}),
            _op('wprs_widget_wp_hooks', {'op': 'core_widgets_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-widget-wp-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-core-misc-hooks':
        ops = [
            _op('wprs_core_misc_hooks', {'op': 'http_transport_and_cache_hooks'}),
            _op('wprs_core_misc_hooks', {'op': 'theme_blocks_speculation_hooks'}),
            _op('wprs_core_misc_hooks', {'op': 'core_runtime_misc_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-misc-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-blocks-recovery-rest-hooks':
        ops = [
            _op('wprs_blocks_recovery_rest_hooks', {'op': 'core_blocks_hooks'}),
            _op('wprs_blocks_recovery_rest_hooks', {'op': 'recovery_app_pw_ai_misc_hooks'}),
            _op('wprs_blocks_recovery_rest_hooks', {'op': 'rest_endpoint_hooks'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-blocks-recovery-rest-hooks', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch1':
        ops = [
            _op('wprs_core_classes_batch1', {'op': 'list_util_and_matches_map'}),
            _op('wprs_core_classes_batch1', {'op': 'speculation_and_token_map'}),
            _op('wprs_core_classes_batch1', {'op': 'error_cache_deps_connectors'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch1', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch2':
        ops = [
            _op('wprs_core_classes_batch2', {'op': 'view_config_data'}),
            _op('wprs_core_classes_batch2', {'op': 'abilities_and_nav_fallback'}),
            _op('wprs_core_classes_batch2', {'op': 'recovery_mode_services'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch2', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch3':
        ops = [
            _op('wprs_core_classes_batch3', {'op': 'http_cookie_encoding_requests'}),
            _op('wprs_core_classes_batch3', {'op': 'simplepie_and_atomlib'}),
            _op('wprs_core_classes_batch3', {'op': 'modules_apppw_menu_converter'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch3', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch4':
        ops = [
            _op('wprs_core_classes_batch4', {'op': 'admin_bar_full'}),
            _op('wprs_core_classes_batch4', {'op': 'font_face_and_interactivity'}),
            _op('wprs_core_classes_batch4', {'op': 'widgets_batch4'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch4', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch5':
        ops = [
            _op('wprs_core_classes_batch5', {'op': 'http_transports_requests_mailer'}),
            _op('wprs_core_classes_batch5', {'op': 'ai_client_adapters'}),
            _op('wprs_core_classes_batch5', {'op': 'ai_client_resolver_and_builder'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch5', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch6':
        ops = [
            _op('wprs_core_classes_batch6', {'op': 'phpass_error_hook_cache'}),
            _op('wprs_core_classes_batch6', {'op': 'http_prefixer_ability'}),
            _op('wprs_core_classes_batch6', {'op': 'plugin_dependencies'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch6', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch7':
        ops = [
            _op('wprs_core_classes_batch7', {'op': 'services_json_and_atom_server'}),
            _op('wprs_core_classes_batch7', {'op': 'diff_table_renderer'}),
            _op('wprs_core_classes_batch7', {'op': 'editors_wp_widget_base'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch7', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch8':
        ops = [
            _op('wprs_core_classes_batch8', {'op': 'diff_ops_and_mapped'}),
            _op('wprs_core_classes_batch8', {'op': 'diff_engines'}),
            _op('wprs_core_classes_batch8', {'op': 'diff_renderers'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch8', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch9':
        ops = [
            _op('wprs_core_classes_batch9', {'op': 'pop3_client'}),
            _op('wprs_core_classes_batch9', {'op': 'magpie_rss'}),
            _op('wprs_core_classes_batch9', {'op': 'snoopy_client'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch9', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch10':
        ops = [
            _op('wprs_core_classes_batch10', {'op': 'cache_compat'}),
            _op('wprs_core_classes_batch10', {'op': 'php_compat'}),
            _op('wprs_core_classes_batch10', {'op': 'connectors_api'}),
            _op('wprs_core_classes_batch10', {'op': 'feed_tags_compat'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch10', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch11':
        ops = [
            _op('wprs_core_classes_batch11', {'op': 'admin_bar_menus'}),
            _op('wprs_core_classes_batch11', {'op': 'fonts_api'}),
            _op('wprs_core_classes_batch11', {'op': 'pluggable_compat'}),
            _op('wprs_core_classes_batch11', {'op': 'blocks_compat'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch11', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch12':
        ops = [
            _op('wprs_core_classes_batch12', {'op': 'load_compat'}),
            _op('wprs_core_classes_batch12', {'op': 'block_template_utils_compat'}),
            _op('wprs_core_classes_batch12', {'op': 'script_modules_api'}),
            _op('wprs_core_classes_batch12', {'op': 'script_loader_compat'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch12', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch13':
        ops = [
            _op('wprs_core_classes_batch13', {'op': 'deprecated_posts_caps'}),
            _op('wprs_core_classes_batch13', {'op': 'deprecated_links_cats'}),
            _op('wprs_core_classes_batch13', {'op': 'deprecated_authors_rss'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch13', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch14':
        import instance
        wp_root = str(instance.SHARED / 'wordpress')
        ops = [
            _op('wprs_core_classes_batch14', {'op': 'deprecated_attach_widgets_usermeta', 'wp_root': wp_root}),
            _op('wprs_core_classes_batch14', {'op': 'deprecated_rel_themes_media', 'wp_root': wp_root}),
            _op('wprs_core_classes_batch14', {'op': 'deprecated_http_misc'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch14', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch15':
        import instance
        wp_root = str(instance.SHARED / 'wordpress')
        ops = [
            _op('wprs_core_classes_batch15', {'op': 'deprecated_part3_meta_media', 'wp_root': wp_root}),
            _op('wprs_core_classes_batch15', {'op': 'deprecated_part3_blocks_styles', 'wp_root': wp_root}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch15', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch16':
        import instance
        wp_root = str(instance.SHARED / 'wordpress')
        ops = [
            _op('wprs_core_classes_batch16', {'op': 'pluggable_https_err_consts', 'wp_root': wp_root}),
            _op('wprs_core_classes_batch16', {'op': 'speculative_view_robots_schema', 'wp_root': wp_root}),
            _op('wprs_core_classes_batch16', {'op': 'abilities_and_ai'}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch16', ops, False, items))
    if selected is None or selected == 'theme:tags-core-classes-batch17':
        import instance
        wp_root = str(instance.SHARED / 'wordpress')
        ops = [
            _op('wprs_core_classes_batch17', {'op': 'http_cache_update_cron'}),
            _op('wprs_core_classes_batch17', {'op': 'templates_bindings_editor', 'wp_root': wp_root}),
            _op('wprs_core_classes_batch17', {'op': 'functions_patterns_routes', 'wp_root': wp_root}),
        ]
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-classes-batch17', ops, False, items))
    if selected is None or selected == 'theme:tags-core-widgets':
        # One request: the widgets keep PHP statics (first instance ids) for the whole process.
        items = [{'path': '/', 'ops': WIDGET_OPS + MEDIA_OPS, 'the_post': False}]
        out.append(_run(native, root, local, binary, config, 'theme:tags-core-widgets', WIDGET_OPS + MEDIA_OPS, False, items))
    if selected is None or selected == 'theme:tags-list-comments':
        items = [{'path': path, 'ops': LIST_OPS, 'the_post': False} for path in ('/', '/?p=1', '/?p=5&cpage=2')]
        out.append(_run(native, root, local, binary, config, 'theme:tags-list-comments', LIST_OPS, False, items))
    if selected is None or selected == 'theme:tags-comments':
        items = [{'path': path, 'ops': COMMENT_OPS, 'the_post': False, 'comment': cid}
                 for path in ('/', '/?p=5', '/?p=5&replytocom=3') for cid in COMMENT_IDS]
        out.append(_run(native, root, local, binary, config, 'theme:tags-comments', COMMENT_OPS, False, items))
    return out


def _ser(value):
    """PHP serialize() for the few scalar and array shapes the seed needs."""
    if isinstance(value, bool):
        return 'b:%d;' % value
    if isinstance(value, int):
        return 'i:%d;' % value
    if isinstance(value, str):
        return 's:%d:"%s";' % (len(value.encode()), value)
    return 'a:%d:{%s}' % (len(value), ''.join(_ser(k) + _ser(v) for k, v in value.items()))


def _sizes(file, width, height, sizes):
    return {'width': width, 'height': height, 'file': file,
            'sizes': {name: {'file': f, 'width': w, 'height': h, 'mime-type': 'image/png'} for name, (f, w, h) in sizes.items()}}


# Attachments 28 and 29 get an image file and size metadata (the fixture has
# none) in both databases so the custom logo covers an image; the rows are
# deleted again afterwards.
SEED_ROWS = {
    'theme:tags-logo': [
        (28, '_wp_attached_file', '2024/01/wprs-logo.png'),
        (28, '_wp_attachment_metadata', _sizes('2024/01/wprs-logo.png', 300, 200, {
            'thumbnail': ('wprs-logo-150x150.png', 150, 150), 'medium': ('wprs-logo-300x200.png', 300, 200)})),
        (29, '_wp_attached_file', '2024/01/other.png'),
        (29, '_wp_attachment_image_alt', 'Other alt'),
    ],
}


_COUNTERS = {}


# Extra comments on post 1 for the comment walker: a six-deep thread, pings, an
# empty comment type, a pending reply and an orphan, in both databases; deleted
# again afterwards.
COMMENT_SEED = [
    (9001, 0, '1', 'comment', 'Walker One', 'http://walker.example/', 'Top <b>one</b> comment.'),
    (9002, 9001, '1', 'comment', 'Walker Two', '', 'Reply depth two.'),
    (9003, 9002, '1', 'comment', 'Walker Three', '', 'Reply depth three.'),
    (9004, 9003, '1', 'comment', 'Walker Four', '', 'Reply depth four.'),
    (9005, 9004, '1', 'comment', 'Walker Five', '', 'Reply depth five.'),
    (9006, 9005, '1', 'comment', 'Walker Six', '', 'Reply depth six.'),
    (9007, 0, '1', 'pingback', 'Ping Site', 'http://ping.example/post', '[&#8230;] a pingback [&#8230;]'),
    (9008, 0, '1', 'trackback', 'Track Site', 'http://track.example/', 'A trackback excerpt.'),
    (9009, 0, '1', '', 'Typeless', '', 'Comment with an empty type.'),
    (9010, 9001, '0', 'comment', 'Pending', '', 'Pending reply.'),
    (9011, 0, '1', 'comment', 'Walker Seven', 'https://other.example/x', 'Second <em>top</em> comment.'),
    (9012, 777, '1', 'comment', 'Orphan', '', 'Parent is missing.'),
    (9013, 9011, '1', 'comment', 'Walker Eight', '', 'Reply to seven.'),
]


# Three typed comments for the comment-type batch job; the scenarios blank their types.
TYPE_SEED = [(9101 + i, 0, '1', 'comment', f'Typed {i}', '', f'Typed comment {i}.') for i in range(3)]


def _seed_comments(insert, seed=COMMENT_SEED, low=9001, high=9099):
    import db_seed
    import instance
    import runner
    for database in (instance.REFERENCE_DB, instance.TARGET_DB):
        if insert:
            _COUNTERS[database + ':comments'] = db_seed.auto_increment(runner.native, database, 'wp_comments')
        runner.native.sql(f"DELETE FROM `{database}`.wp_comments WHERE comment_ID BETWEEN {low} AND {high}")
        if insert:
            for i, (cid, parent, approved, kind, author, url, content) in enumerate(seed):
                date = f'2024-04-01 {i:02d}:00:00'
                runner.native.sql(
                    f"INSERT INTO `{database}`.wp_comments (comment_ID, comment_post_ID, comment_author, comment_author_email, "
                    f"comment_author_url, comment_author_IP, comment_date, comment_date_gmt, comment_content, comment_karma, "
                    f"comment_approved, comment_agent, comment_type, comment_parent, user_id) VALUES ({cid}, 1, '{author}', "
                    f"'w{cid}@example.org', '{url}', '127.0.0.1', '{date}', '{date}', '{content}', 0, '{approved}', 'agent', "
                    f"'{kind}', {parent}, 0)")
        else:
            db_seed.restore_auto_increment(runner.native, database, 'wp_comments', _COUNTERS[database + ':comments'])


def _seed(suite, insert):
    import db_seed
    import instance
    import runner
    if suite == 'theme:tags-list-comments':
        _seed_comments(insert)
    if suite == 'theme:tags-comment-type':
        _seed_comments(insert, TYPE_SEED, 9101, 9103)
    rows = SEED_ROWS['theme:tags-logo'] if suite.startswith('theme:tags-logo') else []
    for database in (instance.REFERENCE_DB, instance.TARGET_DB):
        if rows and insert:
            _COUNTERS[database] = db_seed.auto_increment(runner.native, database, 'wp_postmeta')
        for post, key, value in rows:
            runner.native.sql(f"DELETE FROM `{database}`.wp_postmeta WHERE post_id = {post} AND meta_key = '{key}'")
            if insert:
                # The reference stores PHP serialize(); wprs stores JSON.
                if isinstance(value, dict):
                    value = json.dumps(value, separators=(',', ':')) if database == instance.TARGET_DB else _ser(value)
                runner.native.sql(f"INSERT INTO `{database}`.wp_postmeta (post_id, meta_key, meta_value) VALUES ({post}, '{key}', '{value}')")
        if rows and not insert:
            db_seed.restore_auto_increment(runner.native, database, 'wp_postmeta', _COUNTERS[database])


# Outgoing pings (discover_pingback_server_uri, trackback, do_trackbacks) against an
# offline fixture server (the loopback host and its port are allowed through the
# http_request_host_is_external and http_allowed_safe_ports filters), and three
# posts 9201-9203 carry the ping columns.
PING_POSTS = [
    (9201, 'Ping <i>one</i> &amp; more', 'Hello <b>pings</b> & [more] text', '', '2024-04-01'),
    (9202, 'Excerpted', 'Content that is ignored', 'Short <em>excerpt</em> text', '2024-04-02'),
    (9203, 'Long', 'Word ' * 80 + '&amp; tail', '', '2024-04-03'),
]


_OK = b'<?xml version="1.0"?><methodResponse><params><param><value><string>ok</string></value></param></params></methodResponse>'
_FAULT = (b'<?xml version="1.0"?><methodResponse><fault><value><struct><member><name>faultCode</name><value><int>4</int></value></member>'
          b'<member><name>faultString</name><value><string>Too many parameters.</string></value></member></struct></value></fault></methodResponse>')
# Replies to the XML-RPC pings: (status, body or function of the request body).
XMLRPC_REPLIES = {
    '/xr-ok': (200, _OK),
    '/xr-fault': (200, _FAULT),
    '/xr-500': (500, b'server error'),
    '/xr-204': (204, b''),
    '/xr-first-fails': (200, lambda body: _FAULT if b'extendedPing' in body else _OK),
    '/xr-empty': (200, b''),
    '/xr-blank': (200, b' \n\t '),
    '/xr-decl-doctype': (200, b'<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE methodResponse SYSTEM "x.dtd">\n<methodResponse><params/></methodResponse>'),
    '/xr-doctype-only': (200, b'<!DOCTYPE methodResponse>'),
    '/xr-entity': (200, b'<methodResponse><params><param><value><string>&nbsp;</string></value></param></params></methodResponse>'),
    '/xr-entity-ok': (200, b'<methodResponse><params><param><value><string>&lt;&amp;&#65;&#x42;&quot;&apos;&gt;</string></value></param></params></methodResponse>'),
    '/xr-entity-bad-num': (200, b'<methodResponse><params><param><value><string>&#0;</string></value></param></params></methodResponse>'),
    '/xr-unclosed': (200, b'<methodResponse><params><param>'),
    '/xr-mismatch': (200, b'<methodResponse><params></param></params></methodResponse>'),
    '/xr-trailing-text': (200, b'<methodResponse><params/></methodResponse>junk'),
    '/xr-trailing-root': (200, b'<methodResponse><params/></methodResponse><methodResponse/>'),
    '/xr-trailing-comment': (200, b'<methodResponse><params/></methodResponse>\n<!-- done -->\n'),
    '/xr-comment-first': (200, b'<!-- hi --><methodResponse><params/></methodResponse>'),
    '/xr-comment-dashes': (200, b'<methodResponse><!-- a -- b --></methodResponse>'),
    '/xr-cdata': (200, b'<methodResponse><params><param><value><string><![CDATA[a < b & c]]></string></value></param></params></methodResponse>'),
    '/xr-cdata-end': (200, b'<methodResponse><a>x]]>y</a></methodResponse>'),
    '/xr-pi': (200, b'<methodResponse><?php echo 1 ?><params/></methodResponse>'),
    '/xr-pi-xml': (200, b'<methodResponse><?xml version="1.0"?><params/></methodResponse>'),
    '/xr-attr': (200, b'<methodResponse a="1" b=\'2\'><params/></methodResponse>'),
    '/xr-attr-dup': (200, b'<methodResponse a="1" a="2"><params/></methodResponse>'),
    '/xr-attr-unquoted': (200, b'<methodResponse a=1><params/></methodResponse>'),
    '/xr-attr-lt': (200, b'<methodResponse a="<"><params/></methodResponse>'),
    '/xr-attr-nospace': (200, b'<methodResponse a="1"b="2"><params/></methodResponse>'),
    '/xr-selfclose': (200, b'<methodResponse/>'),
    '/xr-root-other': (200, b'<response><error>0</error></response>'),
    '/xr-root-call': (200, b'<methodCall><methodName>x</methodName></methodCall>'),
    '/xr-root-fault': (200, b'<fault><value><struct><member><name>faultCode</name><value><int>1</int></value></member><member><name>faultString</name><value><string>x</string></value></member></struct></value></fault>'),
    '/xr-root-prefix': (200, b'<methodResponseX/>'),
    '/xr-root-space': (200, b'<methodResponse   a="1"   ><params/></methodResponse>'),
    '/xr-invalid-utf8': (200, b'<methodResponse><params><param><value><string>\xff\xfe</string></value></param></params></methodResponse>'),
    '/xr-utf8': (200, '<methodResponse><params><param><value><string>caf\u00e9 \u2603</string></value></param></params></methodResponse>'.encode()),
    '/xr-control-char': (200, b'<methodResponse><a>\x01</a></methodResponse>'),
    '/xr-fault-nested': (200, b'<methodResponse><params><param><value><struct><member><name>a</name><value><string>b</string></value></member></struct></value></param></params></methodResponse>'),
    '/xr-fault-late': (200, b'<methodResponse><fault><value><struct><member><name>faultCode</name><value><int>1</int></value></member><member><name>faultString</name><value><string>x</string></value></member></struct></value></fault><params/></methodResponse>'),
    '/xr-bad-name': (200, b'<methodResponse><1a/></methodResponse>'),
    '/xr-lt-text': (200, b'<methodResponse>a < b</methodResponse>'),
    '/xr-amp-text': (200, b'<methodResponse>a & b</methodResponse>'),
    '/xr-end-space': (200, b'<methodResponse><params/></methodResponse   >'),
    '/xr-decl-late': (200, b'\n\n<?xml version="1.0"?><methodResponse/>'),
    '/xr-decl-not-first': (200, b'<!-- c --><?xml version="1.0"?><methodResponse/>'),
    '/xr-bom': (200, b'\xef\xbb\xbf<methodResponse/>'),
    '/xr-pb-ok': (200, b'<?xml version="1.0"?><methodResponse><params><param><value><string>Pingback registered</string></value></param></params></methodResponse>'),
    '/xr-pb-48': (200, b'<?xml version="1.0"?><methodResponse><fault><value><struct><member><name>faultCode</name><value><int>48</int></value></member><member><name>faultString</name><value><string>The pingback has already been registered.</string></value></member></struct></value></fault></methodResponse>'),
    '/xr-pb-33': (200, b'<?xml version="1.0"?><methodResponse><fault><value><struct><member><name>faultCode</name><value><int>33</int></value></member><member><name>faultString</name><value><string>The specified target URL cannot be used as a target.</string></value></member></struct></value></fault></methodResponse>'),
    '/xr-multicall-ok': (200, b'<?xml version="1.0"?><methodResponse><params><param><value><array><data><value><array><data><value><string>Hello!</string></value></data></array></value><value><array><data><value><int>42</int></value></data></array></value></data></array></value></param></params></methodResponse>'),
}


class _PingServer:
    """Records every request it gets; the log is read and cleared between the two phases."""

    def __init__(self):
        from http.server import BaseHTTPRequestHandler, HTTPServer
        import threading
        outer = self
        self.log = []

        class Handler(BaseHTTPRequestHandler):
            protocol_version = 'HTTP/1.1'

            def log_message(self, *args):
                pass

            def _send(self, code, body=b'', headers=()):
                self.send_response(code)
                self.send_header('Content-Length', str(len(body)))
                self.send_header('Connection', 'close')
                for key, value in headers:
                    self.send_header(key, value)
                self.end_headers()
                if self.command != 'HEAD' and body:
                    self.wfile.write(body)

            def _record(self, body=b''):
                outer.log.append([self.command, self.path, self.headers.get('User-Agent', ''),
                                  self.headers.get('Content-Type', ''), self.headers.get('X-Ixr-Custom', ''),
                                  body.decode('utf-8', 'replace')])

            def _page(self):
                path = self.path
                if path == '/pb-header':
                    return 200, b'<html></html>', [('X-Pingback', 'http://pb.example/xmlrpc.php'), ('Content-Type', 'text/html')]
                if path == '/pb-live-ok':
                    return 200, b'<html></html>', [('X-Pingback', outer.base + '/xr-pb-ok'), ('Content-Type', 'text/html')]
                if path == '/pb-live-48':
                    return 200, b'<html><head><link rel="pingback" href="' + (outer.base + '/xr-pb-48').encode() + b'" /></head></html>', [('Content-Type', 'text/html')]
                if path == '/pb-live-33':
                    return 200, b'<html></html>', [('X-Pingback', outer.base + '/xr-pb-33'), ('Content-Type', 'text/html')]
                if path == '/pb-image':
                    return 200, b'GIF89a', [('Content-Type', 'image/gif')]
                pages = {
                    '/pb-dq': b'<html><head><link rel="pingback" href="http://pb.example/dq" /></head></html>',
                    '/pb-sq': b"<html><head><link rel='pingback' href='http://pb.example/sq' /></head></html>",
                    '/pb-dq-first': b'<link rel="pingback" href="http://pb.example/zero" />',
                    '/pb-empty-href': b'<html><link rel="pingback" href="" /></html>',
                    '/pb-no-href': b'<html><link rel="pingback" /></html>',
                    '/pb-both': b'<a>x</a><link rel=\'pingback\' href=\'http://pb.example/sq2\' /><link rel="pingback" href="http://pb.example/dq2" />',
                    '/pb-none': b'<html><head></head><body>no link</body></html>',
                }
                if path in pages:
                    return 200, pages[path], [('Content-Type', 'text/html')]
                return 404, b'missing', [('Content-Type', 'text/html')]

            def do_HEAD(self):
                self._record()
                code, body, headers = self._page()
                self.send_response(code)
                self.send_header('Content-Length', str(len(body)))
                for key, value in headers:
                    self.send_header(key, value)
                self.end_headers()

            def do_GET(self):
                self._record()
                code, body, headers = self._page()
                self._send(code, body, headers)

            def do_POST(self):
                length = int(self.headers.get('Content-Length') or 0)
                body = self.rfile.read(length)
                self._record(body)
                name = self.path.split('?')[0]
                if name in XMLRPC_REPLIES:
                    code, reply = XMLRPC_REPLIES[name]
                    if callable(reply):
                        reply = reply(body)
                    self._send(code, reply, [('Content-Type', 'text/xml')])
                    return
                self._send(200, b'<?xml version="1.0"?><response><error>0</error></response>', [('Content-Type', 'text/xml')])

        self.server = HTTPServer(('127.0.0.1', 0), Handler)
        self.base = f'http://127.0.0.1:{self.server.server_address[1]}'
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def take(self):
        log, self.log = self.log, []
        return log

    def close(self):
        self.server.shutdown()
        self.server.server_close()


def _ping_ops(base, uploads):
    ops = [_op('wprs_ping_setup', int(base.rsplit(':', 1)[1]))]
    for url in ('/pb-header', '/pb-dq', '/pb-sq', '/pb-dq-first', '/pb-empty-href', '/pb-no-href', '/pb-both',
                '/pb-none', '/pb-image', '/missing'):
        ops.append(_op('wprs_discover_pingback', base + url))
    for url in ('not a url', '', '//no-scheme.example/x', 'http://127.0.0.1:9/closed', 'ftp://x.example/', uploads + '/2024/a.png',
                base + '/pb-dq#frag'):
        ops.append(_op('wprs_discover_pingback', url))
    tb = base + '/tb'
    for post in (9201, 9202, 9203):
        for url, to_ping, pinged in ((tb, tb, ''), (tb, tb + '\n' + base + '/other', 'http://old.example/\n'), ('', tb, ''),
                                     ('http://127.0.0.1:9/closed', 'http://127.0.0.1:9/closed', ''), (tb, '', tb), (tb + '?a=1&b=2', tb + '?a=1&b=2', '')):
            ops.append(_op('wprs_trackback', {'post': post, 'url': url, 'title': 'T <b>x</b> & "q"', 'excerpt': 'Excerpt\nline ]]> end',
                           'to_ping': to_ping, 'pinged': pinged}))
    for post in (9201, 9202, 9203):
        for to_ping, pinged in ((tb, ''), (tb + '\n' + base + '/two', ''), (tb, tb), ('', ''), (tb + '\n ' + tb, ''),
                                ('http://127.0.0.1:9/closed\n' + tb, 'http://x.example/'), ('javascript:alert(1) ' + tb, ''),
                                ('  ' + tb + '  ', ' ' + tb + ' ')):
            ops.append(_op('wprs_do_trackbacks', {'post': post, 'to_ping': to_ping, 'pinged': pinged}))
    ops.append(_op('wprs_do_trackbacks', {'post': 9201, 'to_ping': tb, 'pinged': '', 'missing': True}))
    for flagged, to_ping, pinged in (([9201], {'9201': tb}, {}), ([9201, 9203], {'9201': tb, '9203': tb + '\n' + base + '/two'}, {'9203': tb}),
                                     ([9202], {'9202': tb, '9201': tb}, {}), ([], {'9201': tb}, {}), ([9201, 9202, 9203], {'9201': tb, '9202': '', '9203': tb}, {'9201': 'http://x.example/'})):
        ops.append(_op('wprs_do_all_trackbacks', {'flagged': flagged, 'to_ping': to_ping, 'pinged': pinged}))
    xr = lambda name: base + '/' + name
    blog = 'Blog <&> "q" \'s'
    for name in XMLRPC_REPLIES:
        ops.append(_op('wprs_weblog_ping', {'server': xr(name), 'blogname': blog}))
    for server, path in ((base + '/xr-first-fails', ''), (base + '/xr-first-fails', '/'), (base + '/xr-ok?a=1&b=2', ''),
                         (base + '/xr-ok?0', ''), (base + '/xr-ok#frag', ''), (base + '/xr-ok', '   '), (base + '/xr-ok', '\t'),
                         (base[len('http://'):], '/xr-ok'), (base[len('http://'):], '/xr-first-fails'), (base[len('http://'):], ' /xr-ok'),
                         (base[len('http://'):], '0'), (base, '/xr-ok'), ('127.0.0.1', '/xr-ok'), ('', ''), ('not a url', ''),
                         ('http://127.0.0.1:9/closed', ''), ('ftp://127.0.0.1/x', ''), ('//127.0.0.1:%s/xr-ok' % base.rsplit(':', 1)[1], ''),
                         (base + '/xr-ok', 'ignored-path')):
        ops.append(_op('wprs_weblog_ping', {'server': server, 'path': path, 'blogname': 'Plain blog'}))
    ops.append(_op('wprs_weblog_ping', {'server': xr('xr-ok'), 'blogname': ''}))
    ops.append(_op('wprs_weblog_ping', {'server': xr('xr-ok'), 'blogname': '0'}))
    ops.append(_op('wprs_weblog_ping', {'server': xr('xr-ok'), 'blogname': 'caf\u00e9 \u2603'}))
    for sites, post in ((xr('xr-ok'), 7), (xr('xr-ok') + '\n' + xr('xr-fault') + '\n' + xr('xr-500'), 9201),
                        ('\n\n ' + xr('xr-ok') + ' \r\n\n  \n' + xr('xr-first-fails') + '\n', 0), ('', 5), ('   \n \n', 6),
                        (xr('xr-ok') + '\r\n' + xr('xr-ok'), 8), ('http://127.0.0.1:9/closed\n' + xr('xr-ok'), 10),
                        ('0\n' + xr('xr-ok'), 11), ('not a url\n' + xr('xr-ok'), 12)):
        ops.append(_op('wprs_weblog_ping', {'generic': True, 'sites': sites, 'post': post, 'blogname': 'Generic blog'}))

    # pingback() + pingback_useragent + pre_ping
    pb_ok = base + '/pb-live-ok'
    pb_48 = base + '/pb-live-48'
    pb_33 = base + '/pb-live-33'
    pb_none = base + '/pb-none'
    pb_root = base + '/'
    for sc in (
        {'post': 9201, 'content': f'<a href="{pb_ok}">ok</a> <a href="{pb_ok}">dup</a> <a href="{pb_root}">root</a> <a href="{pb_none}">none</a>', 'pinged': ''},
        {'post': 9201, 'content': f'<a href="{pb_48}">dup48</a> <a href="{pb_33}">err33</a>', 'pinged': ''},
        {'post': 9201, 'content': f'<a href="{pb_ok}">already</a> <a href="{pb_48}">new48</a>', 'pinged': pb_ok},
        {'post': 9201, 'content': f'<a href="{pb_ok}">filtered-ua</a>', 'pinged': '', 'ua_suffix': ' CustomPB/1.0'},
        {'post': 9201, 'content': '', 'pinged': ''},
        {'post': 9201, 'content': f'<a href="{pb_ok}">missing-post</a>', 'pinged': '', 'missing': True},
    ):
        ops.append(_op('wprs_pingback', sc))

    # IXR_Client, IXR_ClientMulticall, WP_HTTP_IXR_Client (incl. wp_http_ixr_client_headers)
    port_num = int(base.rsplit(':', 1)[1])
    for sc in (
        {'kind': 'client', 'server': base + '/xr-pb-ok'},
        {'kind': 'client', 'server': '127.0.0.1', 'path': '/xr-pb-ok', 'port': port_num, 'timeout': 5, 'php4': True},
        {'kind': 'client', 'server': base + '/xr-pb-ok', 'query': ['pingback.ping', 'http://src.example/a', 'http://dst.example/b'], 'header': 'cli-hdr'},
        {'kind': 'client', 'server': base + '/xr-pb-48', 'query': ['pingback.ping', 'http://src.example/a', 'http://dst.example/b']},
        {'kind': 'client', 'server': base + '/xr-500', 'query': ['demo.sayHello']},
        {'kind': 'client', 'server': base + '/xr-root-other', 'query': ['demo.sayHello']},
        {'kind': 'client', 'server': 'http://127.0.0.1:9/closed', 'query': ['demo.sayHello'], 'debug': True},
        {'kind': 'multicall', 'server': base + '/xr-multicall-ok', 'php4': True,
         'calls': [['demo.sayHello'], ['demo.addTwoNumbers', 10, 32]], 'run_query': True, 'header': 'mc-hdr'},
        {'kind': 'multicall', 'server': base + '/xr-pb-33', 'calls': [['demo.sayHello']], 'run_query': True},
        {'kind': 'http', 'server': base + '/xr-pb-ok?x=1'},
        {'kind': 'http', 'server': '127.0.0.1', 'path': '/xr-pb-ok', 'port': port_num, 'timeout': 3},
        {'kind': 'http', 'server': base + '/xr-pb-ok', 'query': ['demo.sayHello'], 'header': 'orig-hdr', 'filter_header': 'filtered-hdr', 'debug': True},
        {'kind': 'http', 'server': base + '/xr-pb-48', 'query': ['pingback.ping', 'a', 'b']},
        {'kind': 'http', 'server': base + '/xr-500', 'query': ['demo.sayHello']},
        {'kind': 'http', 'server': base + '/xr-root-other', 'query': ['demo.sayHello']},
        {'kind': 'http', 'server': 'http://127.0.0.1:9/closed', 'query': ['demo.sayHello'], 'normalize_transport': True},
    ):
        ops.append(_op('wprs_ixr_client', sc))

    # IXR_IntrospectionServer
    custom_adds = [
        {'method': 'demo.add', 'callback': 'wprs_ixr_cb_add', 'sig': ['int', 'int', 'int'], 'help': 'Adds two integers'},
        {'method': 'demo.echoStr', 'callback': 'wprs_ixr_cb_echo', 'sig': ['string', 'string'], 'help': 'Echoes a string'},
        {'method': 'demo.allTypes', 'callback': 'wprs_ixr_cb_echo',
         'sig': ['string', 'int', 'i4', 'double', 'boolean', 'base64', 'array', 'struct', 'dateTime.iso8601'],
         'help': 'All signature types'},
    ]
    for sc in (
        {'op': 'info'},
        {'op': 'info', 'php4': True, 'add': custom_adds},
        {'op': 'methodHelp', 'add': custom_adds, 'method': 'system.listMethods'},
        {'op': 'methodHelp', 'add': custom_adds, 'method': 'demo.add'},
        {'op': 'methodSignature', 'add': custom_adds, 'method': 'system.listMethods'},
        {'op': 'methodSignature', 'add': custom_adds, 'method': 'demo.allTypes'},
        {'op': 'methodSignature', 'add': custom_adds, 'method': 'no.such'},
        {'op': 'call', 'add': custom_adds, 'method': 'system.listMethods', 'args': []},
        {'op': 'call', 'add': custom_adds, 'method': 'system.getCapabilities', 'args': []},
        {'op': 'call', 'add': custom_adds, 'method': 'system.methodHelp', 'args': ['demo.add']},
        {'op': 'call', 'add': custom_adds, 'method': 'system.methodSignature', 'args': ['demo.add']},
        {'op': 'call', 'add': custom_adds, 'method': 'demo.add', 'args': [10, 32]},
        {'op': 'call', 'add': custom_adds, 'method': 'demo.add', 'args': [10]},
        {'op': 'call', 'add': custom_adds, 'method': 'demo.add', 'args': ['10', 32]},
        {'op': 'call', 'add': custom_adds, 'method': 'demo.echoStr', 'args': 'scalar-wrapped'},
        {'op': 'call', 'add': custom_adds, 'method': 'demo.echoStr', 'args': [True]},
        {'op': 'call', 'add': custom_adds, 'method': 'demo.allTypes', 'args': [1, 2, 3.5, True, 'b64', [1], {'k': 'v'}, {'__ixr_date': True, 'ts': 1700000000}]},
        {'op': 'call', 'add': custom_adds, 'method': 'demo.allTypes', 'args': [1, 2, 3.5, True, 'b64', [1], {'k': 'v'}, 'not-a-date']},
        {'op': 'call', 'add': custom_adds, 'method': 'no.such', 'msg_method': 'no.such', 'args': []},
    ):
        ops.append(_op('wprs_ixr_introspection', sc))

    # Remaining XML-RPC hooks & edge symbols (IXR_Message, wp_xmlrpc_server, xmlrpc.php, post.php)
    sample_call = '<?xml version="1.0"?><methodCall><methodName>demo.sayHello</methodName><params></params></methodCall>'
    for sc in (
        {'op': 'ixr_message_hooks', 'xml': sample_call, 'limit': 2, 'chunk': 16},
        {'op': 'ixr_message_hooks', 'xml': sample_call, 'limit': 100, 'chunk': 16},
        {'op': 'xmlrpc_methods'},
        {'op': 'xmlrpc_login_error'},
        {'op': 'xmlrpc_blog_options'},
        {'op': 'xmlrpc_pingback_error'},
        {'op': 'xmlrpc_prepare_all'},
        {'op': 'xmlrpc_insert_and_publish'},
        {'op': 'magic_call', 'name': 'nonexistent_legacy_method'},
        {'op': 'log_io'},
        {'op': 'entry_hooks'},
    ):
        ops.append(_op('wprs_xmlrpc_hooks', sc))
    return ops


CUSTOMIZE_OPS = [
    _op('wprs_customize_api', {'op': 'partial_basic', 'id': 'blogname', 'args': {'selector': '.site-title', 'render_callback': 'wprs_custom_partial_cb'}}),
    _op('wprs_customize_api', {'op': 'partial_basic', 'id': 'nav_menu_instance[123][abc]', 'args': {'settings': 'blogname', 'container_inclusive': True, 'fallback_refresh': False}}),
    _op('wprs_customize_api', {'op': 'partial_basic', 'id': 'forbidden_partial', 'args': {'settings': ['blogname', 'forbidden_setting']}}),
    _op('wprs_customize_api', {'op': 'partial_basic', 'id': 'cap_fail', 'args': {'settings': ['blogname'], 'capability': 'nonexistent_cap'}}),
    _op('wprs_customize_api', {'op': 'partial_render_filters'}),
    _op('wprs_customize_api', {'op': 'selective_refresh'}),
    _op('wprs_customize_api', {'op': 'filter_setting_update'}),
    _op('wprs_customize_api', {'op': 'manager_registries'}),
    _op('wprs_customize_api', {'op': 'manager_post_values'}),
    _op('wprs_customize_api', {'op': 'manager_validity_and_urls'}),
    _op('wprs_customize_api', {'op': 'date_time_control'}),
    _op('wprs_customize_api', {'op': 'controls_and_sections'}),
    _op('wprs_customize_api', {'op': 'nav_menu_setting'}),
    _op('wprs_customize_api', {'op': 'nav_menu_item_setting'}),
    _op('wprs_customize_api', {'op': 'nav_menus_manager'}),
    _op('wprs_customize_api', {'op': 'nav_menus_queries_and_ajax'}),
    _op('wprs_customize_api', {'op': 'setting_multidimensional'}),
    _op('wprs_customize_api', {'op': 'manager_lifecycle_and_changeset'}),
    _op('wprs_customize_api', {'op': 'manager_starter_and_misc'}),
    _op('wprs_customize_api', {'op': 'widgets_core_and_sanitize'}),
    _op('wprs_customize_api', {'op': 'widgets_hooks_preview_and_controls'}),
]

FEED_HOOK_OPS = [
    _op('wprs_feed_hooks', {'op': 'feed_bloginfo_and_meta'}),
    _op('wprs_feed_hooks', {'op': 'feed_post_and_enclosure'}),
    _op('wprs_feed_hooks', {'op': 'feed_comment_and_fetch'}),
]

FORMATTING_HOOK_OPS = [
    _op('wprs_formatting_hooks', {'op': 'formatting_escaping_and_sanitize'}),
    _op('wprs_formatting_hooks', {'op': 'formatting_texturize_and_clickable'}),
    _op('wprs_formatting_hooks', {'op': 'formatting_excerpt_and_emoji'}),
]

CRON_HOOK_OPS = [
    _op('wprs_cron_hooks', {'op': 'cron_schedule_and_query_hooks'}),
    _op('wprs_cron_hooks', {'op': 'cron_spawn_request_hooks'}),
]

POST_TEMPLATE_HOOK_OPS = [
    _op('wprs_post_template_hooks', {'op': 'pt_body_titles_password'}),
    _op('wprs_post_template_hooks', {'op': 'pt_content_excerpt_meta_guid'}),
    _op('wprs_post_template_hooks', {'op': 'pt_pages_and_revision'}),
]

GENERAL_TEMPLATE_HOOK_OPS = [
    _op('wprs_general_template_hooks', {'op': 'gt_bloginfo_titles_lang'}),
    _op('wprs_general_template_hooks', {'op': 'gt_dates_and_times'}),
    _op('wprs_general_template_hooks', {'op': 'gt_search_login_register'}),
    _op('wprs_general_template_hooks', {'op': 'gt_archives_calendar_generator'}),
    _op('wprs_general_template_hooks', {'op': 'gt_head_footer_editor_admin'}),
]

LINK_TEMPLATE_HOOK_OPS = [
    _op('wprs_link_template_hooks', {'op': 'lt_core_urls'}),
    _op('wprs_link_template_hooks', {'op': 'lt_edit_delete_shortlink'}),
    _op('wprs_link_template_hooks', {'op': 'lt_avatar_hooks'}),
    _op('wprs_link_template_hooks', {'op': 'lt_posts_pagination'}),
    _op('wprs_link_template_hooks', {'op': 'lt_comments_pagination'}),
]

COMMENT_TEMPLATE_HOOK_OPS = [
    _op('wprs_comment_template_hooks', {'op': 'ct_author_class_excerpt_link_reply'}),
    _op('wprs_comment_template_hooks', {'op': 'ct_form_guest_and_closed'}),
    _op('wprs_comment_template_hooks', {'op': 'ct_form_logged_in'}),
    _op('wprs_comment_template_hooks', {'op': 'ct_list_and_template'}),
]

THEME_HOOK_OPS = [
    _op('wprs_theme_hooks', {'op': 'th_paths_and_uris'}),
    _op('wprs_theme_hooks', {'op': 'th_validation_editor_starter_cache'}),
    _op('wprs_theme_hooks', {'op': 'th_switch_and_css'}),
]

FUNCTIONS_HOOK_OPS = [
    _op('wprs_functions_hooks', {'op': 'fn_format_and_headers'}),
    _op('wprs_functions_hooks', {'op': 'fn_mime_and_filetype'}),
    _op('wprs_functions_hooks', {'op': 'fn_enclosure_and_wp_die'}),
]

SCRIPT_LOADER_HOOK_OPS = [
    _op('wprs_script_loader_hooks', {'op': 'sl_tags_and_booleans'}),
    _op('wprs_script_loader_hooks', {'op': 'sl_default_scripts_filters'}),
    _op('wprs_script_loader_hooks', {'op': 'sl_print_and_enqueue_hooks'}),
]


PING_OPTIONS = ('blogname', 'ping_sites')


def _seed_pings(insert, base=None):
    import db_seed
    import instance
    import runner
    for database in (instance.REFERENCE_DB, instance.TARGET_DB):
        if insert:
            _COUNTERS[database + ':posts'] = db_seed.auto_increment(runner.native, database, 'wp_posts')
            _COUNTERS[database + ':postmeta'] = db_seed.auto_increment(runner.native, database, 'wp_postmeta')
            # weblog_ping() scenarios rewrite these two options; keep the originals to put back.
            for name in PING_OPTIONS:
                out = runner.native.sql(f"SELECT HEX(option_value) FROM `{database}`.wp_options WHERE option_name = '{name}'")
                lines = out.strip().splitlines()
                _COUNTERS[database + ':option:' + name] = lines[-1] if len(lines) > 1 else None
        else:
            for name in PING_OPTIONS:
                hexed = _COUNTERS.get(database + ':option:' + name)
                if hexed is not None:
                    runner.native.sql(f"UPDATE `{database}`.wp_options SET option_value = UNHEX('{hexed}') WHERE option_name = '{name}'")
        runner.native.sql(f"DELETE FROM `{database}`.wp_posts WHERE ID BETWEEN 9201 AND 9203")
        runner.native.sql(f"DELETE FROM `{database}`.wp_postmeta WHERE post_id BETWEEN 9201 AND 9203")
        if insert:
            for pid, title, content, excerpt, day in PING_POSTS:
                esc = lambda v: v.replace("\\", "\\\\").replace("'", "\\'")
                runner.native.sql(
                    f"INSERT INTO `{database}`.wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, "
                    f"post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, "
                    f"post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES ({pid}, 1, "
                    f"'{day} 00:00:00', '{day} 00:00:00', '{esc(content)}', '{esc(title)}', '{esc(excerpt)}', 'publish', 'open', "
                    f"'open', '', 'ping-{pid}', '', '', '2024-04-01 00:00:00', '2024-04-01 00:00:00', '', 0, '', 0, 'post', '', 0)")
        else:
            db_seed.restore_auto_increment(runner.native, database, 'wp_posts', _COUNTERS[database + ':posts'])
            db_seed.restore_auto_increment(runner.native, database, 'wp_postmeta', _COUNTERS[database + ':postmeta'])


def _run_pings(native, root, local, binary, config):
    import instance
    server = _PingServer()
    suite = 'theme:tags-pings'
    uploads = None
    try:
        siteurl = native.wp('option', 'get', 'siteurl').strip()
        ops = _ping_ops(server.base, siteurl + '/wp-content/uploads')
        items = [{'path': '/', 'ops': ops, 'the_post': False}]
        _seed_pings(True, server.base)
        try:
            inputs = local / f'theme-tags-{os.getpid()}-pings.json'
            inputs.write_text(json.dumps(items))
            try:
                expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-tags-check.php'), str(inputs)))
                reference_log = server.take()
                result = subprocess.run([str(binary), 'query-check', '--tags', '--config', str(config), str(inputs)],
                                        text=True, capture_output=True, timeout=120)
                target_log = server.take()
            finally:
                inputs.unlink(missing_ok=True)
        finally:
            _seed_pings(False)
        if result.returncode:
            raise RuntimeError('Template tag probe failed: ' + result.stderr)
        actual = json.loads(result.stdout)
        differences = []
        for want, got in zip(expected, actual):
            if 'rows' not in got or len(want['rows']) != len(got['rows']):
                differences.append({'path': want['path'], 'reference': want, 'wprs': got})
                continue
            for op, w, g in zip(ops, want['rows'], got['rows']):
                if w != g:
                    differences.append({'path': want['path'], 'op': op, 'reference': w, 'wprs': g})
        # Both servers must have sent the same requests, in the same order.
        if reference_log != target_log:
            for i, (w, g) in enumerate(zip(reference_log, target_log)):
                if w != g:
                    differences.append({'request': i, 'reference': w, 'wprs': g})
                    break
            else:
                differences.append({'requests': [len(reference_log), len(target_log)]})
        return {'id': suite, 'kind': 'theme',
                'passed': len(actual) == len(expected) == len(items) and not differences,
                'programs': len(ops), 'differences': differences[:20]}
    finally:
        server.close()


def _run(native, root, local, binary, config, suite, ops, the_post, items=None):
    _seed(suite, True)
    try:
        return _run_seeded(native, root, local, binary, config, suite, ops, the_post, items)
    finally:
        _seed(suite, False)


def _run_seeded(native, root, local, binary, config, suite, ops, the_post, items=None):
    items = items or [{'path': path, 'ops': ops, 'the_post': the_post} for path in SUITE_PATHS.get(suite, PATHS)]
    inputs = local / f'theme-tags-{os.getpid()}-{suite.split(":")[1]}.json'
    inputs.write_text(json.dumps(items))
    try:
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-tags-check.php'), str(inputs)))
        result = subprocess.run([str(binary), 'query-check', '--tags', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=120)
    finally:
        inputs.unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError('Template tag probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = []
    for want, got in zip(expected, actual):
        if 'rows' not in got or len(want['rows']) != len(got['rows']):
            differences.append({'path': want['path'], 'reference': want, 'wprs': got})
            continue
        for op, w, g in zip(ops, want['rows'], got['rows']):
            if w != g:
                differences.append({'path': want['path'], 'op': op, 'reference': w, 'wprs': g})
    return {'id': suite, 'kind': 'theme',
            'passed': len(actual) == len(expected) == len(items) and not differences,
            'programs': len(items) * len(ops), 'differences': differences[:20]}
