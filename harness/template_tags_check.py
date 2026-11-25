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
    'theme:tags-logo': ['/'],
    'theme:tags-logo-post': ['/?p=5'],
    'theme:tags-logo-page': ['/?page_id=12'],
    'theme:tags-logo-paged': ['/?paged=2'],
}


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
    'theme:tags-archives': ([
        _op('get_calendar', {'initial': True, 'display': False}),
        *[_op('wp_get_archives', {'type': kind, 'format': fmt, 'show_post_count': count, 'echo': 0})
          for kind in ('monthly', 'yearly', 'daily', 'weekly', 'postbypost')
          for fmt in ('html', 'option', 'link', 'custom')
          for count in (0, 1)],
    ], False),
}


def cases(native, root, local, binary, config, selected):
    out = []
    for suite, (ops, the_post) in SUITES.items():
        if selected is not None and selected != suite:
            continue
        out.append(_run(native, root, local, binary, config, suite, ops, the_post))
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


def _seed(suite, insert):
    import db_seed
    import instance
    import runner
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


def _run(native, root, local, binary, config, suite, ops, the_post):
    _seed(suite, True)
    try:
        return _run_seeded(native, root, local, binary, config, suite, ops, the_post)
    finally:
        _seed(suite, False)


def _run_seeded(native, root, local, binary, config, suite, ops, the_post):
    items = [{'path': path, 'ops': ops, 'the_post': the_post} for path in SUITE_PATHS.get(suite, PATHS)]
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
