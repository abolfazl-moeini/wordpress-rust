"""Differential vectors for screen.php (5), list-table.php (2),
_WP_List_Table_Compat (3), remaining WP_List_Table (5), dashboard.php (12),
and wp_check_php_version (1).
"""

SOURCE_SCREEN = 'wp-admin/includes/screen.php'
SOURCE_LT = 'wp-admin/includes/list-table.php'
SOURCE_DASH = 'wp-admin/includes/dashboard.php'

PROGRAMS = {
    'get_column_headers': [
        {
            'ops': [
                ['get_current_screen'],
                ['set_current_screen', 'edit-post'],
                ['get_current_screen'],
                ['add_screen_option', 'per_page', {'label': 'Posts', 'default': 20}],
                ['register_column_headers', 'my-custom-screen', {'cb': '<input type="checkbox" />', 'title': 'Title', 'date': 'Date'}],
                ['get_column_headers', 'my-custom-screen'],
                ['add_meta_box', 'submitdiv', 'Publish', 'edit-post', 'side', 'high', None],
                ['add_meta_box', 'box1', 'Box One', 'edit-post', 'normal', 'core', None],
                ['add_meta_box', 'box2', 'Box Two', 'edit-post', 'normal', 'default', {'__widget_basename': 'Clean Two'}],
                ['set_hidden_meta_boxes', 'edit-post', ['box2']],
                ['meta_box_prefs', 'edit-post'],
            ],
        },
    ],
    '_get_list_table': [
        {
            'ops': [
                ['_get_list_table', 'WP_Posts_List_Table', 'edit-post'],
                ['_get_list_table', 'WP_Users_List_Table', 'users'],
                ['_get_list_table', 'Nonexistent_Table', 'edit-post'],
                ['set_hidden_columns', 'compat-scr', ['author']],
                ['compat_construct', 'compat-scr', {'cb': 'CB', 'title': 'Title', 'author': 'Author'}],
                ['compat_get_columns'],
                ['compat_get_column_info'],
                ['list_table_abstract', 'ajax_user_can'],
                ['list_table_abstract', 'prepare_items'],
                ['list_table_abstract', 'get_columns'],
                ['months_dropdown', [[2026, 11], [2025, 1]], 202611, 'Filter by date', False],
                ['months_dropdown', [], 0, 'Filter by date', False],
                ['months_dropdown', [[2026, 11]], 0, 'Filter by date', True],
                ['ajax_response', '<tr><td>row</td></tr>', 1, 1],
                ['ajax_response', '<tr><td>rows</td></tr>', 42, 3],
            ],
        },
    ],
    'wp_print_community_events_markup': [
        {
            'ops': [
                ['set_current_screen', 'dashboard'],
                ['wp_add_dashboard_widget', 'dashboard_quick_press', 'Quick Draft', '__return_null', None, None, 'normal', 'core', True, None, '/wp-admin/index.php'],
                ['wp_add_dashboard_widget', 'dashboard_browser_nag', 'Browser Nag', '__return_null', None, None, 'normal', 'core', True, None, '/wp-admin/index.php'],
                ['wp_add_dashboard_widget', 'custom_w', 'Custom Widget', '__return_null', 'wprs_ds_ctrl', {'foo': 'bar'}, 'normal', 'core', True, None, '/wp-admin/index.php'],
                ['wp_add_dashboard_widget', 'custom_w_edit', 'Editing Widget', '__return_null', 'wprs_ds_ctrl', None, 'normal', 'core', True, 'custom_w_edit', '/wp-admin/index.php?edit=custom_w_edit'],
                ['wp_dashboard_trigger_widget_control', 'custom_w'],
                ['wp_dashboard_trigger_widget_control', 'missing_w'],
                ['_wp_dashboard_control_callback', 'custom_w'],
                ['wp_dashboard', 2],
                ['wp_dashboard', 0],
                ['wp_dashboard_empty'],
                ['wp_print_community_events_markup', 'http://127.0.0.1:8889/wp-admin/admin-ajax.php'],
                ['wp_print_community_events_templates'],
            ],
        },
    ],
    'wp_dashboard_browser_nag': [
        {
            'ops': [
                ['wp_check_browser_version', '', None],
                ['wp_check_browser_version', 'TestUA/1.0', {'name': 'Chrome', 'insecure': True, 'update_url': 'https://example.com/update', 'img_src': 'http://example.com/b.png', 'img_src_ssl': 'https://example.com/b.png'}],
                ['dashboard_browser_nag_class', ['postbox'], {'insecure': True}],
                ['dashboard_browser_nag_class', ['postbox'], {'insecure': False}],
                ['wp_dashboard_browser_nag', {'name': 'Chrome', 'insecure': True, 'update_url': 'https://example.com/update', 'img_src': 'http://example.com/b.png', 'img_src_ssl': 'https://example.com/b.png'}, False, False, 'en_US'],
                ['wp_dashboard_browser_nag', {'name': 'Firefox', 'insecure': False, 'update_url': 'https://example.com/ff', 'img_src': '', 'img_src_ssl': ''}, False, False, 'en_US'],
                ['wp_dashboard_browser_nag', {'name': 'IE', 'insecure': True, 'update_url': 'https://example.com/ie', 'img_src': '', 'img_src_ssl': ''}, True, False, 'en_US'],
                ['wp_dashboard_browser_nag', False, False, False, 'en_US'],
                ['wp_check_php_version', {'recommended_version': '8.3', 'is_acceptable': True, 'is_secure': True, 'is_lower_than_future_minimum': False}, None],
                ['wp_check_php_version', {'recommended_version': '8.3', 'is_acceptable': True, 'is_secure': True, 'is_lower_than_future_minimum': False}, False],
                ['dashboard_php_nag_class', ['postbox'], {'is_secure': False, 'is_lower_than_future_minimum': True}],
                ['dashboard_php_nag_class', ['postbox'], {'is_secure': True, 'is_lower_than_future_minimum': True}],
                ['dashboard_php_nag_class', ['postbox'], {'is_secure': True, 'is_lower_than_future_minimum': False}],
                ['wp_dashboard_php_nag', {'is_secure': False, 'is_lower_than_future_minimum': True, 'recommended_version': '8.3'}, '8.3.20'],
                ['wp_dashboard_php_nag', {'is_secure': False, 'is_lower_than_future_minimum': False, 'recommended_version': '8.3'}, '8.3.20'],
                ['wp_dashboard_php_nag', {'is_secure': True, 'is_lower_than_future_minimum': True, 'recommended_version': ''}, '8.3.20'],
                ['wp_dashboard_php_nag', {'is_secure': True, 'is_lower_than_future_minimum': False, 'recommended_version': '8.3'}, '8.3.20'],
                ['wp_dashboard_php_nag', False, '8.3.20'],
            ],
        },
    ],
}

GOLDENS = {
    'get_column_headers': (SOURCE_SCREEN, len(PROGRAMS['get_column_headers'])),
    '_get_list_table': (SOURCE_LT, len(PROGRAMS['_get_list_table'])),
    'wp_print_community_events_markup': (SOURCE_DASH, len(PROGRAMS['wp_print_community_events_markup'])),
    'wp_dashboard_browser_nag': (SOURCE_DASH, len(PROGRAMS['wp_dashboard_browser_nag'])),
}


def programs_for(function):
    return PROGRAMS[function]
