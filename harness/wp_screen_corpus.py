"""Stateful WP_Screen API vectors. Ordering, types and rendered bytes are significant."""

SOURCE = 'wp-admin/includes/class-wp-screen.php'

PROGRAMS = {
    'WP_Screen::in_admin': [
        {'ops': [
            ['in_admin'], ['in_admin', 'site'], ['in_admin', 'network'],
            ['in_admin', 'user'], ['in_admin', ''], ['in_admin', '0'],
            ['is_block_editor'], ['is_block_editor', True], ['is_block_editor', None],
            ['is_block_editor', '0'], ['is_block_editor', 'false'],
            ['is_block_editor', []], ['is_block_editor', [0]], ['is_block_editor', 0],
            ['set_parentage', 'edit.php?post_type=page'],
            ['set_parentage', 'some.php/path.php.php?one?two'], ['set_parentage', ''],
        ]},
        {'front': True, 'ops': [
            ['in_admin'], ['in_admin', 'site'], ['in_admin', 'front'],
            ['in_admin', '0'], ['set_parentage', '?only-query'], ['is_block_editor'],
        ]},
    ],
    'WP_Screen::get_option': [
        {'ops': [
            ['get_options'], ['get_option', 'missing'],
            ['add_option', 'layout_columns', {'max': 3, 'default': 2, 'one': None, '0': 'zero'}],
            ['add_option', 'per_page'], ['add_option', 'empty', None],
            ['get_option', 'layout_columns', 'max'], ['get_option', 'layout_columns', 'missing'],
            ['get_option', 'layout_columns', 'one'], ['get_option', 'layout_columns', '0'],
            ['get_option', 'empty'], ['get_option', 'per_page'],
            ['add_option', 'layout_columns', False], ['get_option', 'layout_columns'],
            ['get_options'], ['remove_option', 'missing'], ['remove_option', 'per_page'],
            ['get_option', 'per_page'], ['get_options'], ['remove_options'], ['get_options'],
        ]},
        {'ops': [
            ['add_option', '5', 'éx'], ['get_option', '5', '1'],
            ['get_option', '5', '-1'], ['get_option', '5', '9'],
            ['get_option', '5', 'x'], ['add_option', '05', 0], ['get_options'],
            ['remove_option', '5'], ['get_options'],
        ]},
    ],
    'WP_Screen::add_help_tab': [
        {'ops': [
            ['get_help_sidebar'], ['get_help_tabs'], ['get_help_tab', 'missing'],
            ['add_help_tab', {'title': 'Missing ID'}],
            ['add_help_tab', {'id': 'missing-title'}],
            ['add_help_tab', {'id': '0', 'title': 'Empty ID'}],
            ['add_help_tab', {'id': 'zero-title', 'title': '0'}],
            ['add_help_tab', {'id': 'late', 'title': 'Late', 'priority': 30}],
            ['add_help_tab', {'id': 'First Tab%20é!', 'title': 'First', 'priority': -4}],
            ['add_help_tab', {'id': 'next', 'title': 'Next', 'priority': -4}],
            ['add_help_tab', {'id': 'FirstTab', 'title': 'Replaced', 'priority': -4,
                              'content': '<em>a</em>', 'callback': 'fixture', 'extra': 7}],
            ['add_help_tab', 'id=query-tab&title=Query+tab&priority=5'],
            ['get_help_tab', 'First Tab%20é!'], ['get_help_tab', 'FirstTab'],
            ['get_help_tabs'], ['set_help_sidebar', '<b>Sidebar</b>'], ['get_help_sidebar'],
            ['remove_help_tab', 'FirstTab'], ['get_help_tabs'],
            ['remove_help_tabs'], ['get_help_tabs'], ['get_help_sidebar'],
            ['set_help_sidebar', ''], ['get_help_sidebar'],
        ]},
        {'ops': [
            ['add_help_tab', {'id': '12', 'title': 'Numeric ID'}],
            ['add_help_tab', {'id': '_default', 'title': 'Default'}],
            ['get_help_tabs'], ['remove_help_tab', '12'], ['get_help_tab', '12'],
            ['get_help_tabs'],
        ]},
    ],
    'WP_Screen::render_screen_reader_content': [
        {'ops': [
            ['get_screen_reader_content'], ['get_screen_reader_text', 'heading_list'],
            ['render_screen_reader_content'], ['set_screen_reader_content'],
            ['get_screen_reader_content'], ['render_screen_reader_content', 'heading_pagination'],
            ['set_screen_reader_content', {
                'heading_views': None, 'heading_list': '<em>Posts & pages</em>',
                'heading_pagination': '', 'custom': False, 'count': 0,
            }],
            ['get_screen_reader_content'], ['get_screen_reader_text', 'heading_views'],
            ['get_screen_reader_text', 'custom'], ['render_screen_reader_content', 'heading_views'],
            ['render_screen_reader_content', 'heading_pagination'], ['render_screen_reader_content', 'custom'],
            ['render_screen_reader_content', 'count'], ['render_screen_reader_content', 'heading_list', 'h3'],
            ['remove_screen_reader_content'], ['get_screen_reader_content'],
            ['render_screen_reader_content', 'heading_list'],
        ]},
        {'ops': [
            ['set_screen_reader_content', 'heading_list=Books+list&3=first&9=second&other%5B%5D=child'],
            ['get_screen_reader_content'], ['get_screen_reader_text', 'heading_list'],
            ['render_screen_reader_content', 'heading_list', 'p'],
            ['set_screen_reader_content', {'only': 'new'}], ['get_screen_reader_content'],
        ]},
    ],
}

GOLDENS = {function: (SOURCE, len(cases)) for function, cases in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function]
