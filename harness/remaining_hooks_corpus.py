"""Differential vectors for the 23 remaining non-overlapping dynamic hooks across:
- wp-includes/l10n.php (gettext_{$domain}, gettext_with_context_{$domain},
  ngettext_{$domain}, ngettext_with_context_{$domain})
- wp-includes/ms-blogs.php (blog_option_{$option})
- wp-includes/update.php (update_plugins_{$hostname}, update_themes_{$hostname})
- wp-includes/deprecated.php ({$boundary}_post_rel_link)
- wp-includes/view-config.php & class-wp-view-config-data.php
- wp-admin/includes/class-wp-ms-themes-list-table.php
  (theme_action_links_{$stylesheet}, after_theme_row_{$stylesheet})
- wp-admin/update.php (update-custom_{$action})
- wp-includes/plugin.php & wp-includes/class-wp-hook.php
- wp-admin/includes/noop.php
"""

PROGRAMS = {
    'translate_with_gettext_context': [
        {
            'domain': 'wprs-demo',
            'hostname': 'updates.example.test',
            'stylesheet': 'twentytwentyfive',
            'action': 'wprs-probe',
            'kind': 'postType',
            'name': 'Page',
        },
    ],
    'get_blog_option': [
        {
            'edit_action': 'wprs_net_edit',
            'sites_msg_action': 'custom_updated',
            'screens': [
                {'screen': 'site-themes-network', 'action': 'enable-selected', 'items': ['twentytwentyfive'], 'site_id': 1},
                {'screen': 'site-users-network', 'action': 'remove', 'items': ['2', '3'], 'site_id': 1},
                {'screen': 'sites-network', 'action': 'archive', 'items': ['2'], 'site_id': 0},
                {'screen': 'themes-network', 'action': 'enable-selected', 'items': ['twentytwentyfour'], 'site_id': 0},
                {'screen': 'users-network', 'action': 'spam', 'items': ['4'], 'site_id': 0},
            ],
        },
    ],
}

GOLDEN_SCRIPT = 'harness/php/remaining-hooks-golden.php'

GOLDENS = {
    'translate_with_gettext_context': (
        'wp-includes/l10n.php',
        len(PROGRAMS['translate_with_gettext_context']),
    ),
    'get_blog_option': (
        'wp-includes/ms-blogs.php',
        len(PROGRAMS['get_blog_option']),
    ),
}


def programs_for(function):
    return PROGRAMS[function]
