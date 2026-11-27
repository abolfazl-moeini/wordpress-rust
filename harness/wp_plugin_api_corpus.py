"""Differential vectors for wp-admin/includes/plugin.php (34 functions)."""

SOURCE = 'wp-admin/includes/plugin.php'

PROGRAMS = {
    'add_menu_page': [
        {
            'caps': ['manage_options', 'edit_posts', 'edit_users'],
            'admin_url': 'http://127.0.0.1:8889/wp-admin/',
            'ops': [
                ['add_menu_page', 'Top Title', 'Top Menu', 'manage_options', 'my-top-slug', 'my_cb', '', None],
                ['add_menu_page', 'Pos 25', 'Pos Menu', 'manage_options', 'pos-slug', '', 'dashicons-admin-tools', 25],
                ['add_menu_page', 'Collide 25', 'Collide Menu', 'manage_options', 'collide-slug', '', 'https://example.com/icon.png', 25],
                ['add_menu_page', 'Float Pos', 'Float Menu', 'manage_options', 'float-slug', '', 'none', 30.5],
                ['add_menu_page', 'Submenu Wrapper', 'Submenu Menu', 'manage_options', 'parent-slug', '', '', None],
                ['add_submenu_page', 'parent-slug', 'Child One', 'Child 1', 'manage_options', 'child-one', 'child_cb', None],
                ['add_submenu_page', 'parent-slug', 'Child Zero', 'Child 0', 'manage_options', 'child-zero', '', 0],
                ['add_submenu_page', 'parent-slug', 'Child Mid', 'Child Mid', 'manage_options', 'child-mid', '', 1],
                ['add_submenu_page', 'parent-slug', 'Child Denied', 'Denied', 'super_secret', 'child-denied', '', None],
                ['remove_submenu_page', 'parent-slug', 'child-mid'],
                ['remove_submenu_page', 'parent-slug', 'missing-sub'],
                ['remove_menu_page', 'float-slug'],
                ['remove_menu_page', 'missing-top'],
                ['menu_page_url', 'my-top-slug', True],
                ['menu_page_url', 'child-one', False],
                ['menu_page_url', 'unregistered-slug', True],
                ['dump_menu'],
            ],
        },
        {
            'caps': ['manage_options', 'edit_posts', 'edit_users', 'upload_files', 'manage_links', 'moderate_comments', 'edit_theme_options', 'activate_plugins', 'read'],
            'admin_url': 'http://127.0.0.1:8889/wp-admin/',
            'admin_page_hooks': {
                'tools.php': 'tools',
                'options-general.php': 'settings',
                'themes.php': 'appearance',
                'plugins.php': 'plugins',
                'users.php': 'users',
                'profile.php': 'profile',
                'index.php': 'dashboard',
                'edit.php': 'posts',
                'upload.php': 'media',
                'link-manager.php': 'links',
                'edit.php?post_type=page': 'pages',
                'edit-comments.php': 'comments',
            },
            'ops': [
                ['add_management_page', 'Tools P', 'Tools M', 'manage_options', 'tools-slug', 'cb', None],
                ['add_options_page', 'Opts P', 'Opts M', 'manage_options', 'opts-slug', '', None],
                ['add_theme_page', 'Theme P', 'Theme M', 'edit_theme_options', 'theme-slug', '', None],
                ['add_plugins_page', 'Plug P', 'Plug M', 'activate_plugins', 'plug-slug', '', None],
                ['add_users_page', 'Users P', 'Users M', 'read', 'users-slug', '', None],
                ['set_ctx', {'caps': ['read']}],
                ['add_users_page', 'Profile P', 'Profile M', 'read', 'profile-slug', '', None],
                ['set_ctx', {'caps': ['manage_options', 'edit_posts', 'upload_files', 'manage_links', 'moderate_comments', 'read']}],
                ['add_dashboard_page', 'Dash P', 'Dash M', 'read', 'dash-slug', '', None],
                ['add_posts_page', 'Posts P', 'Posts M', 'edit_posts', 'posts-slug', '', None],
                ['add_media_page', 'Media P', 'Media M', 'upload_files', 'media-slug', '', None],
                ['add_links_page', 'Links P', 'Links M', 'manage_options', 'links-slug', '', None],
                ['add_pages_page', 'Pages P', 'Pages M', 'edit_posts', 'pages-slug', '', None],
                ['add_comments_page', 'Comments P', 'Comments M', 'moderate_comments', 'comments-slug', '', None],
                ['menu_page_url', 'tools-slug', False],
                ['menu_page_url', 'pages-slug', False],
                ['dump_menu'],
            ],
        },
    ],
    'get_admin_page_parent': [
        {
            'caps': ['manage_options', 'edit_posts'],
            'admin_page_hooks': {'options-general.php': 'settings', 'edit.php': 'posts'},
            'wp_real_parent_file': {'old-parent.php': 'options-general.php'},
            'ops': [
                ['add_menu_page', 'My Top Page', 'My Top', 'manage_options', 'my-top', 'cb', '', None],
                ['add_options_page', 'My Opts Page', 'My Opts', 'manage_options', 'my-opts.php', 'cb', None],
                ['add_submenu_page', 'my-top', 'My Sub Page', 'My Sub', 'edit_posts', 'my-sub', 'cb', None],
                ['get_admin_page_parent', 'old-parent.php'],
                ['get_admin_page_parent', 'tools.php'],
                ['set_ctx', {'pagenow': 'admin.php', 'plugin_page': 'my-top', 'parent_file': '', 'title': ''}],
                ['get_admin_page_parent', ''],
                ['get_admin_page_title'],
                ['user_can_access_admin_page'],
                ['get_plugin_page_hookname', 'my-opts.php', 'options-general.php'],
                ['get_plugin_page_hook', 'my-opts.php', 'options-general.php'],
                ['get_plugin_page_hook', 'missing-page', 'options-general.php'],
                ['set_ctx', {'pagenow': 'options-general.php', 'plugin_page': 'my-opts.php', 'parent_file': '', 'title': ''}],
                ['get_admin_page_parent', ''],
                ['get_admin_page_title'],
                ['user_can_access_admin_page'],
                ['set_ctx', {'pagenow': 'admin.php', 'plugin_page': 'my-sub', 'parent_file': '', 'title': ''}],
                ['get_admin_page_parent', ''],
                ['get_admin_page_title'],
                ['user_can_access_admin_page'],
                ['set_ctx', {'pagenow': 'admin.php', 'plugin_page': 'unregistered-page', 'parent_file': '', 'title': ''}],
                ['user_can_access_admin_page'],
                ['set_ctx', {'pagenow': 'admin.php', 'plugin_page': 'my-sub', 'caps': [], 'parent_file': '', 'title': ''}],
                ['user_can_access_admin_page'],
            ],
        },
    ],
    'add_allowed_options': [
        {
            'ops': [
                ['add_allowed_options', {'general': ['blogname', 'blogdescription'], 'reading': ['posts_per_page']}],
                ['add_allowed_options', {'general': ['blogname', 'siteurl']}],
                ['dump_allowed_options'],
                ['remove_allowed_options', {'general': ['blogdescription', 'nonexistent']}],
                ['dump_allowed_options'],
                ['add_allowed_options', {'custom': ['opt_a', 'opt_b']}, {'custom': ['opt_a']}],
                ['remove_allowed_options', {'custom': ['opt_a']}, {'custom': ['opt_a', 'opt_b']}],
                ['set_ctx', {'new_allowed_options': {'writing': ['default_category'], 'general': ['admin_email']}}],
                ['option_update_filter', {'general': ['blogname']}],
                ['set_ctx', {'new_allowed_options': None}],
                ['option_update_filter', {'general': ['blogname']}],
            ],
        },
    ],
    'get_plugin_data': [
        {
            'files': {
                'demo-plugin/demo-plugin.php': (
                    "<?php\n/*\n"
                    "Plugin Name: <strong>Demo</strong> <script>alert(1)</script> Plugin\n"
                    "Plugin URI: https://example.com/demo?a=1&b=2\n"
                    "Description: A \"great\" plugin's <em>description</em> with <a href=\"https://example.com\" onclick=\"x()\">link</a>.\n"
                    "Version: 1.2.3\n"
                    "Author: Jane <abbr title=\"Dev\">Doe</abbr>\n"
                    "Author URI: https://example.com/jane\n"
                    "Requires at least: 6.5\n"
                    "Requires PHP: 8.1\n"
                    "*/\n"
                ),
                'net-only/net-only.php': (
                    "<?php\n/*\n"
                    "Plugin Name: Net Only\n"
                    "Network: true\n"
                    "Text Domain: custom-td\n"
                    "*/\n"
                ),
                'legacy-net.php': (
                    "<?php\n/*\n"
                    "Plugin Name: Legacy Net\n"
                    "Site Wide Only: true\n"
                    "*/\n"
                ),
            },
            'active_plugins': ['demo-plugin/demo-plugin.php', 'paused-plug/paused-plug.php'],
            'paused_plugins': {
                'paused-plug': {'type': 1, 'message': 'Fatal boom', 'file': 'paused-plug.php', 'line': 42},
                'inactive-paused': {'type': 1, 'message': 'Inactive boom', 'file': 'inactive.php', 'line': 7},
            },
            'ops': [
                ['get_plugin_data', 'demo-plugin/demo-plugin.php', True, False],
                ['get_plugin_data', 'demo-plugin/demo-plugin.php', False, False],
                ['get_plugin_data', 'net-only/net-only.php', True, False],
                ['get_plugin_data', 'legacy-net.php', False, False],
                ['_get_plugin_data_markup_translate', 'demo-plugin/demo-plugin.php', {
                    'Name': 'Plain <em>Name</em> <a href="x">bad</a>',
                    'PluginURI': 'https://example.org/p',
                    'Version': '2.0',
                    'Description': 'Test -- "quotes"',
                    'Author': 'Alice',
                    'AuthorURI': 'https://example.org/alice',
                    'TextDomain': 'demo-plugin',
                    'DomainPath': '',
                }, True, False],
                ['_get_dropins'],
                ['_sort_uname_callback', {'Name': 'Plugin 2'}, {'Name': 'Plugin 10'}],
                ['_sort_uname_callback', {'Name': 'alpha'}, {'Name': 'ALPHA'}],
                ['_sort_uname_callback', {'Name': 'Zeta'}, {'Name': 'beta'}],
                ['is_plugin_active', 'demo-plugin/demo-plugin.php'],
                ['is_plugin_active', 'missing/missing.php'],
                ['is_plugin_inactive', 'demo-plugin/demo-plugin.php'],
                ['is_plugin_inactive', 'missing/missing.php'],
                ['is_plugin_active_for_network', 'demo-plugin/demo-plugin.php'],
                ['is_plugin_paused', 'paused-plug/paused-plug.php'],
                ['is_plugin_paused', 'inactive-paused/inactive.php'],
                ['is_plugin_paused', 'demo-plugin/demo-plugin.php'],
                ['wp_get_plugin_error', 'paused-plug/paused-plug.php'],
                ['wp_get_plugin_error', 'demo-plugin/demo-plugin.php'],
            ],
        },
        {
            'ops': [
                ['is_network_only_plugin', 'hello.php'],
                ['is_network_only_plugin', '  hello.php  '],
                ['is_network_only_plugin', 'nonexistent-plugin.php'],
            ],
        },
    ],
}

GOLDENS = {function: (SOURCE, len(cases)) for function, cases in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function]
