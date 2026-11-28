"""Differential vectors for WP_Screen (11), post.php (8), template.php (6), misc.php (2)."""

SOURCE_SCREEN = 'wp-admin/includes/class-wp-screen.php'
SOURCE_POST = 'wp-admin/includes/post.php'
SOURCE_TPL = 'wp-admin/includes/template.php'
SOURCE_MISC = 'wp-admin/includes/misc.php'

PROGRAMS = {
    'WP_Screen::render_screen_options': [
        {
            'ops': [
                ['set_screen', {
                    'id': 'widgets',
                    'base': 'widgets',
                    'post_type': '',
                    'taxonomy': '',
                    'columns': 2,
                    'options': {
                        'layout_columns': {'max': 3, 'default': 2},
                        'per_page': {'label': 'Items', 'default': 25, 'option': 'widgets_per_page'},
                    },
                    'column_headers': {'cb': 'CB', 'title': 'Title', 'author': 'Author', 'comments': '<span>Comments</span>'},
                    'hidden_columns': ['author'],
                    'has_meta_boxes': True,
                    'user_options': {'widgets_per_page': 30},
                }],
                ['set_current_screen'],
                ['add_old_compat_help', 'Old help text'],
                ['get_columns'],
                ['show_screen_options'],
                ['render_meta_boxes_preferences'],
                ['render_list_table_columns_preferences'],
                ['render_screen_layout'],
                ['render_per_page_options'],
                ['render_screen_options', True],
                ['render_screen_options', False],
                ['set_screen', {'id': 'edit-post', 'base': 'edit', 'post_type': 'post', 'posts_list_mode': 'excerpt'}],
                ['set_current_screen'],
                ['render_view_mode'],
                ['set_screen', {'id': 'edit-post', 'base': 'edit', 'post_type': 'post', 'posts_list_mode': 'list'}],
                ['render_view_mode'],
            ],
        },
    ],
    '_wp_get_allowed_postdata': [
        {
            'ops': [
                ['_wp_get_allowed_postdata', {'post_title': 'Hi', 'meta_input': {'k': 'v'}, 'file': '/tmp/x', 'guid': 'http://x', 'post_status': 'draft'}],
                ['postbox_classes', 'mybox', 'post', None, ['mybox', 'other']],
                ['postbox_classes', 'mybox', 'post', 'mybox', ['mybox']],
                ['postbox_classes', 'openbox', 'post', None, ['mybox']],
                ['taxonomy_meta_box_sanitize_cb_checkboxes', 'category', ['1', '42', 'abc']],
                ['taxonomy_meta_box_sanitize_cb_input', 'post_tag', 'alpha, beta, , gamma'],
                ['taxonomy_meta_box_sanitize_cb_input', 'post_tag', ['one', '', 'two']],
                ['_disable_block_editor_for_navigation_post_type', True, 'wp_navigation'],
                ['_disable_block_editor_for_navigation_post_type', True, 'post'],
                ['_disable_content_editor_for_navigation_post_type', 'wp_navigation'],
                ['_enable_content_editor_for_navigation_post_type', 'wp_navigation'],
                ['_disable_content_editor_for_navigation_post_type', 'post'],
                ['wp_edit_attachments_query_vars', {'m': '202611', 'cat': '3', 'attachment-filter': 'post_mime_type:image'}, True, 20, 1],
                ['wp_edit_attachments_query_vars', {'attachment-filter': 'trash', 'detached': '1', 'mine': '1', 'post_mime_type': 'invalid'}, True, 20, 1],
            ],
        },
    ],
    '_wp_admin_html_begin': [
        {
            'admin_url': 'http://127.0.0.1:8889/wp-admin/',
            'ops': [
                ['_wp_admin_html_begin', False],
                ['_wp_admin_html_begin', True],
                ['_wp_block_editor_posts_page_notice'],
                ['do_block_editor_incompatible_meta_box', None],
                ['_post_states', {}],
                ['_post_states', {'draft': 'Draft', 'sticky': 'Sticky'}],
                ['get_media_states', 100, 100, 100],
                ['get_media_states', 100, 0, 0],
                ['_media_states', 100, 100, 100],
                ['_media_states', 100, 100, 0],
                ['wp_admin_canonical_url', '127.0.0.1:8889', '/wp-admin/edit.php?post_type=post&updated=1&trashed=2'],
                ['set_theme_ctx', 'inc/helpers.php', 'twentytwentyone'],
                ['wp_print_theme_file_tree', {
                    'style.css': 'style.css',
                    'inc': {'helpers.php': 'inc/helpers.php'},
                }],
            ],
        },
    ],
}

GOLDENS = {
    'WP_Screen::render_screen_options': (SOURCE_SCREEN, len(PROGRAMS['WP_Screen::render_screen_options'])),
    '_wp_get_allowed_postdata': (SOURCE_POST, len(PROGRAMS['_wp_get_allowed_postdata'])),
    '_wp_admin_html_begin': (SOURCE_TPL, len(PROGRAMS['_wp_admin_html_begin'])),
}


def programs_for(function):
    return PROGRAMS[function]
