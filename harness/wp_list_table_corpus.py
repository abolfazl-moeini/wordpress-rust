"""Differential vectors for wp-admin/includes/class-wp-list-table.php (40 methods)."""

SOURCE = 'wp-admin/includes/class-wp-list-table.php'

PROGRAMS = {
    'WP_List_Table::__construct': [
        {
            'construct_args': {'plural': 'My Posts!', 'singular': 'My Post!', 'ajax': True, 'screen': 'edit-post'},
            'ops': [
                ['reconstruct', {'plural': 'My Posts!', 'singular': 'My Post!', 'ajax': True, 'screen': 'edit-post'}],
                ['reconstruct', {'screen': 'my_custom_screen'}],
                ['__isset', '_args'],
                ['__isset', '_actions'],
                ['__get', '_args'],
                ['__set', '_pagination', '<div>cached</div>'],
                ['__isset', '_pagination'],
                ['__get', '_pagination'],
                ['__unset', '_pagination'],
                ['__call', 'get_table_classes', []],
                ['__call', 'nonexistent_method', []],
                ['set_pagination_args', {'total_items': 55, 'per_page': 20}],
                ['get_pagination_arg', 'total_items'],
                ['get_pagination_arg', 'total_pages'],
                ['get_pagination_arg', 'per_page'],
                ['get_pagination_arg', 'missing'],
                ['set_env', {'request': {'paged': '2'}}],
                ['get_pagenum'],
                ['get_pagination_arg', 'page'],
                ['set_env', {'request': {'paged': '99'}}],
                ['get_pagenum'],
                ['set_env', {'request': {'paged': '-5'}}],
                ['get_pagenum'],
                ['set_env', {'user_options': {'my_per_page': 35}}],
                ['get_items_per_page', 'my_per_page', 20],
                ['get_items_per_page', 'unset_per_page', 15],
                ['has_items'],
                ['no_items'],
                ['set_table', {'items': [{'id': 1}]}],
                ['has_items'],
                ['set_env', {'request': {'action': 'trash'}}],
                ['current_action'],
                ['set_env', {'request': {'action': '-1'}}],
                ['current_action'],
                ['set_env', {'request': {'action': 'trash', 'filter_action': 'Filter'}}],
                ['current_action'],
                ['get_table_classes'],
                ['set_env', {'posts_list_mode': 'excerpt'}],
                ['get_table_classes'],
                ['_js_vars'],
            ],
        },
    ],
    'WP_List_Table::get_views_links': [
        {
            'construct_args': {'plural': 'posts', 'singular': 'post', 'screen': 'edit-post'},
            'request_uri': '/wp-admin/edit.php?post_type=post&attachment-filter=1',
            'ops': [
                ['get_views_links', {
                    'all': {'url': 'edit.php?post_type=post', 'label': 'All (5)', 'current': True},
                    'publish': {'url': 'edit.php?post_status=publish', 'label': 'Published (3)', 'current': False},
                }],
                ['get_views'],
                ['views'],
                ['set_table', {'views': {
                    'all': '<a href="edit.php" class="current">All</a>',
                    'draft': '<a href="edit.php?status=draft">Draft</a>',
                }}],
                ['get_views'],
                ['views'],
                ['get_bulk_actions'],
                ['bulk_actions', 'top'],
                ['set_table', {'bulk_actions': {
                    'edit': 'Edit',
                    'trash': 'Move to Trash',
                    'Status': {'publish': 'Publish', 'draft': 'Draft'},
                }}],
                ['get_bulk_actions'],
                ['bulk_actions', 'top'],
                ['bulk_actions', 'bottom'],
                ['row_actions', {}, False],
                ['row_actions', {'edit': '<a href="#">Edit</a>', 'trash': '<a href="#">Trash</a>'}, False],
                ['row_actions', {'edit': '<a href="#">Edit</a>'}, True],
                ['set_env', {'posts_list_mode': 'excerpt'}],
                ['row_actions', {'edit': '<a href="#">Edit</a>'}, False],
                ['view_switcher', 'list'],
                ['view_switcher', 'excerpt'],
            ],
        },
    ],
    'WP_List_Table::get_column_info': [
        {
            'construct_args': {'plural': 'posts', 'singular': 'post', 'screen': 'edit-post'},
            'ops': [
                ['set_table', {
                    'columns': {'cb': '<input type="checkbox" />', 'title': 'Title', 'author': 'Author', 'date': 'Date'},
                    'hidden_columns': ['author'],
                    'sortable_columns': {
                        'title': 'title',
                        'date': ['date', True, 'Date', 'Table ordered by Date.', 'desc'],
                    },
                }],
                ['get_sortable_columns'],
                ['get_default_primary_column_name'],
                ['get_primary_column'],
                ['get_primary_column_name'],
                ['get_column_info'],
                ['get_column_count'],
                ['set_table', {
                    'column_headers': [{'cb': 'CB', 'title': 'Title', 'date': 'Date'}, ['date'], {}],
                }],
                ['get_column_info'],
                ['get_column_count'],
            ],
        },
    ],
    'WP_List_Table::print_column_headers': [
        {
            'construct_args': {'plural': 'posts', 'singular': 'post', 'screen': 'edit-post'},
            'http_host': '127.0.0.1:8889',
            'request_uri': '/wp-admin/edit.php?paged=2&post_type=post',
            'ops': [
                ['set_table', {
                    'columns': {'cb': '<input type="checkbox" />', 'title': 'Title', 'comments': 'Comments', 'date': 'Date'},
                    'hidden_columns': ['comments'],
                    'sortable_columns': {
                        'title': ['title', False, 'Title', 'Table ordered by Title.', ''],
                        'date': ['date', True, 'Date', 'Table ordered by Date.', 'desc'],
                    },
                }],
                ['print_table_description'],
                ['print_column_headers', True],
                ['print_column_headers', False],
                ['set_env', {'get': {'orderby': 'title', 'order': 'asc'}}],
                ['print_table_description'],
                ['print_column_headers', True],
                ['set_env', {'get': {'orderby': 'title', 'order': 'desc'}}],
                ['print_table_description'],
            ],
        },
    ],
    'WP_List_Table::single_row_columns': [
        {
            'construct_args': {'plural': 'posts', 'singular': 'post', 'screen': 'edit-post'},
            'http_host': '127.0.0.1:8889',
            'request_uri': '/wp-admin/edit.php',
            'ops': [
                ['set_table', {
                    'columns': {'cb': '<input type="checkbox" />', 'title': 'Title', 'author': '<span>Author</span>'},
                    'hidden_columns': ['author'],
                    'bulk_actions': {'trash': 'Move to Trash'},
                    'primary_aria_label_key': 'aria',
                }],
                ['display_rows_or_placeholder'],
                ['display_tablenav', 'bottom'],
                ['extra_tablenav', 'bottom'],
                ['column_default', {'title': 'Hello', 'author': 'Alice'}, 'title'],
                ['column_cb', {'cb': '<input type="checkbox" value="1" />'}],
                ['get_primary_column_aria_label', {'aria': 'Hello World'}],
                ['handle_row_actions', {'title': 'Hello'}, 'title', 'title'],
                ['handle_row_actions', {'title': 'Hello'}, 'author', 'title'],
                ['single_row_columns', {'cb': '<input type="checkbox" value="1" />', 'title': 'Hello', 'author': 'Alice', 'aria': 'Hello Post'}],
                ['single_row', {'cb': '<input type="checkbox" value="2" />', 'title': 'Second', 'author': 'Bob', 'aria': ''}],
                ['set_table', {
                    'items': [
                        {'cb': '<input type="checkbox" value="1" />', 'title': 'One', 'author': 'Alice', 'aria': 'Post One'},
                        {'cb': '<input type="checkbox" value="2" />', 'title': 'Two', 'author': 'Bob', 'aria': ''},
                    ],
                }],
                ['set_pagination_args', {'total_items': 25, 'per_page': 10}],
                ['display_rows'],
                ['display_rows_or_placeholder'],
                ['display_tablenav', 'bottom'],
            ],
        },
    ],
}

GOLDENS = {fn: (SOURCE, len(cases)) for fn, cases in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function]
