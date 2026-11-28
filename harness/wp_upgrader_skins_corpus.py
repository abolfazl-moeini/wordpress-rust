"""Differential vectors for 6 Upgrader Skin classes (34 methods):
- WP_Upgrader_Skin (15)
- Automatic_Upgrader_Skin (5)
- WP_Ajax_Upgrader_Skin (5)
- Plugin_Upgrader_Skin (2)
- Theme_Upgrader_Skin (2)
- Language_Pack_Upgrader_Skin (5)
"""

SOURCE_BASE = 'wp-admin/includes/class-wp-upgrader-skin.php'
SOURCE_AUTO = 'wp-admin/includes/class-automatic-upgrader-skin.php'
SOURCE_LP = 'wp-admin/includes/class-language-pack-upgrader-skin.php'

PROGRAMS = {
    'WP_Upgrader_Skin::__construct': [
        {
            'ops': [
                ['skin_construct', {'title': 'My Upgrade', 'url': 'update.php'}],
                ['skin_set_upgrader', {'hello': 'Installing %s&#8230;'}],
                ['skin_add_strings'],
                ['skin_req_fs', True],
                ['skin_header'],
                ['skin_header'],
                ['skin_before'],
                ['skin_feedback', 'hello', ['<b>Plugin &amp; Co</b>']],
                ['skin_feedback', '', []],
                ['skin_error', 'Plain error'],
                ['skin_error', {'wp_error': [['bad', 'Failed:', '<i>details</i>']]}],
                ['skin_after'],
                ['skin_bulk_header'],
                ['skin_bulk_footer'],
                ['skin_set_result', True],
                ['skin_decrement', 'plugin'],
                ['skin_set_result', 'up_to_date'],
                ['skin_decrement', 'plugin'],
                ['skin_set_result', False],
                ['skin_decrement', 'plugin'],
                ['skin_hide_process_failed', [['err', 'msg', None]]],
                ['skin_footer'],
                ['skin_footer'],
            ],
        },
    ],
    'Automatic_Upgrader_Skin::feedback': [
        {
            'ops': [
                ['auto_reset', {'step': 'Step %s complete'}],
                ['auto_req_fs', '/tmp', True],
                ['auto_feedback', 'step', ['1']],
                ['auto_feedback', '<em>ok</em> <div>stripped</div>', []],
                ['auto_feedback', {'wp_error': [['e1', 'Boom', None]]}, []],
                ['auto_feedback', [], []],
                ['auto_header_footer', 'Buffered <strong>msg</strong>'],
                ['auto_get_messages'],
                ['ajax_construct', {'title': 'Ajax'}, {'bad_key': 'Err %s'}],
                ['ajax_error', 'bad_key', ['404']],
                ['ajax_error', {'wp_error': [['disk', 'Disk full', '<b>/var</b>']]}, []],
                ['ajax_feedback', {'wp_error': [['net', 'Timeout', None]]}, []],
                ['ajax_get_error_codes'],
                ['ajax_get_error_messages'],
            ],
        },
    ],
    'Language_Pack_Upgrader_Skin::__construct': [
        {
            'ops': [
                ['plugin_skin_construct', {'plugin': 'hello/hello.php'}, False, False],
                ['plugin_skin_after', True, 'hello/hello.php', True],
                ['plugin_skin_after', False, 'hello/hello.php', True],
                ['theme_skin_construct', {'theme': 'twentytwentyone'}],
                ['theme_skin_after', True, 'Twenty Twenty-One', 'twentytwentyone', 'twentytwentyone', 'twentytwentyone', True, True],
                ['theme_skin_after', True, 'Other Theme', 'other', 'other', 'twentytwentyone', True, True],
                ['theme_skin_after', False, 'Other Theme', 'other', 'other', 'twentytwentyone', True, True],
                ['lp_skin_construct', {'skip_header_footer': False}],
                ['lp_skin_before', 'WordPress', 'fr_FR'],
                ['lp_skin_error', 'Download failed'],
                ['lp_skin_after'],
                ['lp_skin_bulk_footer', True],
                ['lp_skin_construct', {'skip_header_footer': True}],
                ['lp_skin_bulk_footer', True],
            ],
        },
    ],
}

GOLDENS = {
    'WP_Upgrader_Skin::__construct': (SOURCE_BASE, len(PROGRAMS['WP_Upgrader_Skin::__construct'])),
    'Automatic_Upgrader_Skin::feedback': (SOURCE_AUTO, len(PROGRAMS['Automatic_Upgrader_Skin::feedback'])),
    'Language_Pack_Upgrader_Skin::__construct': (SOURCE_LP, len(PROGRAMS['Language_Pack_Upgrader_Skin::__construct'])),
}


def programs_for(function):
    return PROGRAMS[function]
