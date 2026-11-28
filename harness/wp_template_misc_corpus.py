"""Differential vectors for wp-admin/includes/template.php (16) & misc.php (14)."""

SOURCE_TPL = 'wp-admin/includes/template.php'
SOURCE_MISC = 'wp-admin/includes/misc.php'

PROGRAMS = {
    'add_meta_box': [
        {
            'ops': [
                ['convert_to_screen', 'post'],
                ['convert_to_screen', 'edit-post'],
                ['add_meta_box', 'box_a', 'Box A', 'cb_a', 'post', 'normal', 'default', {'k': 1}],
                ['add_meta_box', 'box_b', 'Box B', 'cb_b', ['post', 'page'], 'side', 'high', None],
                ['add_meta_box', 'box_a', 'Box A Core', 'cb_core', 'post', 'normal', 'core', None],
                ['add_meta_box', 'box_c', 'Box C', 'cb_c', 'post', 'advanced', '', None],
                ['remove_meta_box', 'box_b', 'post', 'side'],
                ['add_meta_box', 'box_b', 'Box B Core Readd', 'cb_b2', 'post', 'side', 'core', None],
                ['dump_meta_boxes'],
            ],
        },
    ],
    'add_settings_section': [
        {
            'ops': [
                ['add_settings_section', 'sec1', 'Section 1', 'sec_cb', 'general', {'before_section': '<div class="%s">', 'after_section': '</div>', 'section_class': 'my-sec'}],
                ['add_settings_section', 'sec_misc', 'Misc Sec', 'cb2', 'misc', {}],
                ['add_settings_section', 'sec_priv', 'Priv Sec', 'cb3', 'privacy', {}],
                ['add_settings_field', 'fld1', 'Field 1', 'fld_cb', 'general', 'sec1', {'label_for': 'f1', 'class': 'row-f1'}],
                ['add_settings_field', 'fld_misc', 'Field Misc', 'fld_cb2', 'misc', 'default', {}],
                ['add_settings_field', 'fld_priv', 'Field Priv', 'fld_cb3', 'privacy', 'default', {}],
                ['dump_settings_reg'],
                ['add_settings_error', 'my_opt', 'code_err', 'Bad value!', 'error'],
                ['add_settings_error', 'my_opt', 'code_ok', 'Saved!', 'updated'],
                ['add_settings_error', 'other_opt', 'code_warn', 'Careful', 'warning'],
                ['get_settings_errors', ''],
                ['get_settings_errors', 'my_opt'],
                ['settings_errors', '', False, False],
                ['settings_errors', 'my_opt', False, False],
                ['set_ctx', {'settings_updated': True}],
                ['settings_errors', '', False, True],
            ],
        },
    ],
    'get_submit_button': [
        {
            'ops': [
                ['get_submit_button', '', 'primary large', 'submit', True, ''],
                ['get_submit_button', 'Publish & Save', 'primary small custom-cls', 'pub', False, {'id': 'custom-id', 'data-x': 'a"b'}],
                ['get_submit_button', 'Cancel', 'secondary button-secondary', '', True, 'disabled="disabled"'],
                ['submit_button', 'Go', 'primary', 'go_btn', True, ''],
                ['wp_star_rating', {'rating': 4.5, 'type': 'rating', 'number': 1234, 'echo': True}],
                ['wp_star_rating', {'rating': 90, 'type': 'percent', 'number': 1, 'echo': False}],
                ['wp_star_rating', {'rating': '3,5', 'type': 'rating', 'number': 0, 'echo': True}],
                ['_local_storage_notice'],
                ['_wp_posts_page_notice'],
                ['set_ctx', {'request_s': 'hello \\"world\\" & <tag>'}],
                ['_admin_search_query'],
                ['wp_comment_trashnotice'],
                ['set_ctx', {'post_password': 'p@ss"word<1>'}],
                ['the_post_password'],
            ],
        },
    ],
    'extract_from_markers': [
        {
            'use_tmp': True,
            'files': {
                'existing.htaccess': "# Top comment\n# BEGIN WordPress\n# old comment\nRewriteEngine On\nRewriteRule ^index\\.php$ - [L]\n# END WordPress\n# Footer\n",
            },
            'ops': [
                ['extract_from_markers', 'missing.htaccess', 'WordPress'],
                ['extract_from_markers', 'existing.htaccess', 'WordPress'],
                ['insert_with_markers', 'existing.htaccess', 'WordPress', ['RewriteEngine On', 'RewriteBase /']],
                ['extract_from_markers', 'existing.htaccess', 'WordPress'],
                ['read_file', 'existing.htaccess'],
                ['insert_with_markers', 'fresh.htaccess', 'MyMarker', 'Line One\nLine Two'],
                ['extract_from_markers', 'fresh.htaccess', 'MyMarker'],
                ['read_file', 'fresh.htaccess'],
            ],
        },
    ],
    'wp_make_theme_file_tree': [
        {
            'admin_url': 'http://127.0.0.1:8889/wp-admin/',
            'ops': [
                ['wp_make_theme_file_tree', {
                    'style.css': '/abs/style.css',
                    'inc/helpers.php': '/abs/inc/helpers.php',
                    'inc/sub/deep.php': '/abs/inc/sub/deep.php',
                }],
                ['wp_make_plugin_file_tree', [
                    'my-plugin/my-plugin.php',
                    'my-plugin/includes/core.php',
                    'my-plugin/includes/admin/ui.php',
                ]],
                ['set_ctx', {'plugin_editor_file': 'my-plugin/includes/core.php', 'plugin_editor_plugin': 'my-plugin/my-plugin.php'}],
                ['wp_print_plugin_file_tree', {
                    'my-plugin.php': 'my-plugin/my-plugin.php',
                    'includes': {
                        'core.php': 'my-plugin/includes/core.php',
                    },
                }],
                ['set_ctx', {'get_vars': {'a': 'from_get', 'b': 'only_get'}, 'post_vars': {'a': 'from_post'}}],
                ['wp_reset_vars', ['a', 'b', 'c']],
                ['show_message', 'Hello admin', None],
                ['show_message', 'Failed', 'details here'],
                ['wp_admin_viewport_meta', 'width=device-width,initial-scale=1.0'],
                ['wp_page_reload_on_back_button_js'],
                ['set_ctx', {'pagenow': 'post.php'}],
                ['wp_heartbeat_set_suspension', {'interval': 60}],
                ['set_ctx', {'pagenow': 'edit.php'}],
                ['wp_heartbeat_set_suspension', {'interval': 60}],
                ['set_ctx', {'current_screen_id': 'privacy'}],
                ['_wp_privacy_settings_filter_draft_page_titles', 'Privacy Policy', 'draft'],
                ['_wp_privacy_settings_filter_draft_page_titles', 'Privacy Policy', 'publish'],
                ['set_ctx', {'current_screen_id': 'edit-page'}],
                ['_wp_privacy_settings_filter_draft_page_titles', 'Privacy Policy', 'draft'],
                ['got_mod_rewrite'],
                ['got_url_rewrite'],
                ['wp_doc_link_parse', '<?php function my_local() { wp_head(); $obj->skip_me(); esc_html( get_option("x") ); } ?>'],
                ['wp_doc_link_parse', ''],
            ],
        },
    ],
}

GOLDENS = {
    'add_meta_box': (SOURCE_TPL, len(PROGRAMS['add_meta_box'])),
    'add_settings_section': (SOURCE_TPL, len(PROGRAMS['add_settings_section'])),
    'get_submit_button': (SOURCE_TPL, len(PROGRAMS['get_submit_button'])),
    'extract_from_markers': (SOURCE_MISC, len(PROGRAMS['extract_from_markers'])),
    'wp_make_theme_file_tree': (SOURCE_MISC, len(PROGRAMS['wp_make_theme_file_tree'])),
}


def programs_for(function):
    return PROGRAMS[function]
