"""Differential vectors for 6 WP_List_Table subclasses (30 methods):
- WP_Application_Passwords_List_Table (12)
- WP_Themes_List_Table (11)
- WP_Post_Comments_List_Table (4)
- WP_Links_List_Table::column_default (1)
- WP_Privacy_Data_Export_Requests_List_Table::get_primary_column_aria_label (1)
- WP_Privacy_Data_Removal_Requests_List_Table::get_primary_column_aria_label (1)
"""

SOURCE_AP = 'wp-admin/includes/class-wp-application-passwords-list-table.php'
SOURCE_TH = 'wp-admin/includes/class-wp-themes-list-table.php'
SOURCE_PC = 'wp-admin/includes/class-wp-post-comments-list-table.php'

PROGRAMS = {
    'WP_Application_Passwords_List_Table::get_columns': [
        {
            'ops': [
                ['app_pw_get_columns'],
                ['app_pw_default_primary'],
                ['app_pw_prepare_items', [
                    {'uuid': 'u-1', 'name': 'CLI <Bot>', 'created': 1700000000, 'last_used': 1700500000, 'last_ip': '127.0.0.1'},
                    {'uuid': 'u-2', 'name': 'CI Runner', 'created': 0, 'last_used': 0, 'last_ip': ''},
                ]],
                ['app_pw_column_name', {'uuid': 'u-1', 'name': 'CLI <Bot>'}],
                ['app_pw_column_created', {'created': 1700000000}],
                ['app_pw_column_created', {'created': 0}],
                ['app_pw_column_last_used', {'last_used': 1700500000}],
                ['app_pw_column_last_used', {'last_used': 0}],
                ['app_pw_column_last_ip', {'last_ip': '127.0.0.1'}],
                ['app_pw_column_last_ip', {'last_ip': ''}],
                ['app_pw_column_revoke', {'uuid': 'u-1', 'name': 'CLI <Bot>'}],
                ['app_pw_column_default', {'uuid': 'u-1'}, 'custom_col'],
                ['app_pw_display_tablenav', 'top'],
                ['app_pw_display_tablenav', 'bottom'],
                ['app_pw_single_row', {'uuid': 'u-1', 'name': 'CLI <Bot>', 'created': 1700000000, 'last_used': 0, 'last_ip': ''}],
                ['app_pw_print_js_template_row'],
            ],
        },
    ],
    'WP_Themes_List_Table::__construct': [
        {
            'ops': [
                ['themes_construct', 'themes', 'themes'],
                ['themes_ajax_user_can', True],
                ['themes_ajax_user_can', False],
                ['themes_get_columns'],
                ['themes_prepare_items', [], 'twentytwentyone', '', [], 1],
                ['themes_no_items', False, True, False, 1, 'http://127.0.0.1:8889/wp-admin/', 'http://127.0.0.1:8889/wp-admin/network/', 'Test Site'],
                ['themes_tablenav', 'top'],
                ['themes_display', False, True, False, False, 'http://127.0.0.1:8889/wp-admin/', 'http://127.0.0.1:8889/wp-admin/customize.php'],
                ['themes_prepare_items', [
                    {'stylesheet': 'twentytwentyone', 'template': 'twentytwentyone', 'name': 'Twenty Twenty-One', 'version': '2.0', 'author': 'WordPress', 'author_uri': '', 'description': 'Classic theme', 'tags': ['blog', 'custom-logo'], 'screenshot': '', 'parent_name': None},
                ], 'other-active', 'twenty', ['blog'], 1],
                ['themes_search_theme', {'stylesheet': 'twentytwentyone', 'template': 'twentytwentyone', 'name': 'Twenty Twenty-One', 'version': '2.0', 'author': 'WordPress', 'author_uri': '', 'description': 'Classic theme', 'tags': ['blog', 'custom-logo'], 'screenshot': '', 'parent_name': None}],
                ['themes_search_theme', {'stylesheet': 'alpha', 'template': 'alpha', 'name': 'Alpha', 'version': '1.0', 'author': 'Me', 'author_uri': '', 'description': 'Desc', 'tags': ['news'], 'screenshot': '', 'parent_name': None}],
                ['themes_no_items', False, True, False, 1, 'http://127.0.0.1:8889/wp-admin/', 'http://127.0.0.1:8889/wp-admin/network/', 'Test Site'],
                ['themes_js_vars', 'twenty', {'extra': 'val'}],
            ],
        },
    ],
    'WP_Post_Comments_List_Table::get_column_info': [
        {
            'ops': [
                ['post_comments_get_column_info'],
                ['post_comments_get_table_classes'],
                ['post_comments_get_per_page'],
                ['post_comments_display', True],
                ['post_comments_display', False],
                ['links_column_default', 'custom_col', 42],
                ['privacy_export_aria_label', 'user@example.com'],
                ['privacy_removal_aria_label', 'erase@example.com'],
            ],
        },
    ],
}

GOLDENS = {
    'WP_Application_Passwords_List_Table::get_columns': (SOURCE_AP, len(PROGRAMS['WP_Application_Passwords_List_Table::get_columns'])),
    'WP_Themes_List_Table::__construct': (SOURCE_TH, len(PROGRAMS['WP_Themes_List_Table::__construct'])),
    'WP_Post_Comments_List_Table::get_column_info': (SOURCE_PC, len(PROGRAMS['WP_Post_Comments_List_Table::get_column_info'])),
}


def programs_for(function):
    return PROGRAMS[function]
