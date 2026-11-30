"""Golden corpus for remaining wp-admin/includes/update.php functions."""

GOLDEN_SCRIPT = 'harness/php/admin-update-golden.php'

FIND_CORE_CASES = [
    {'updates': []},
    {
        'updates': [
            {'response': 'upgrade', 'current': '7.2.0', 'locale': 'en_US'},
            {'response': 'latest', 'current': '7.1.4', 'locale': 'en_US'},
        ],
    },
    {
        'updates': [
            {'response': 'autoupdate', 'current': '7.1.5', 'locale': 'en_US'},
            {'response': 'autoupdate', 'current': '7.1.7', 'locale': 'en_US'},
            {'response': 'autoupdate', 'current': '7.1.6', 'locale': 'en_US'},
        ],
    },
]

CHECKSUMS_CASES = [
    {
        'version': '7.1.4',
        'locale': 'en_US',
        'mock_status': 200,
        'mock_body': '{"checksums":{"index.php":"abc123","wp-load.php":"def456"}}',
    },
    {
        'version': '7.1.4',
        'locale': 'fr_FR',
        'mock_status': 404,
        'mock_body': 'not found',
    },
]

PLUGIN_ROW_CASES = [
    {
        'file': 'missing/missing.php',
        'response': None,
        'plugin_name': 'Missing',
        'plugin_uri': 'https://example.com',
        'admin_base_url': 'http://example.com/wp-admin/',
        'active': False,
        'colspan': 3,
        'can_update_plugins': False,
        'compatible_php': True,
        'update_php_url': 'https://wordpress.org/support/update-php/',
        'update_nonce_url': 'http://example.com/wp-admin/update.php?action=upgrade-plugin&amp;plugin=missing/missing.php&amp;_wpnonce=abc',
    },
    {
        'file': 'akismet/akismet.php',
        'response': {
            'id': 'w.org/plugins/akismet',
            'slug': 'akismet',
            'plugin': 'akismet/akismet.php',
            'new_version': '5.4',
            'url': 'https://wordpress.org/plugins/akismet/',
            'package': '',
            'requires_php': '7.4',
        },
        'plugin_name': 'Akismet Anti-spam',
        'plugin_uri': 'https://akismet.com/',
        'admin_base_url': 'http://example.com/wp-admin/',
        'active': False,
        'colspan': 3,
        'can_update_plugins': False,
        'compatible_php': True,
        'update_php_url': 'https://wordpress.org/support/update-php/',
        'update_nonce_url': 'http://example.com/wp-admin/update.php?action=upgrade-plugin&amp;plugin=akismet/akismet.php&amp;_wpnonce=abc',
    },
    {
        'file': 'akismet/akismet.php',
        'response': {
            'id': 'w.org/plugins/akismet',
            'slug': 'akismet',
            'plugin': 'akismet/akismet.php',
            'new_version': '5.4',
            'url': 'https://wordpress.org/plugins/akismet/',
            'package': '',
            'requires_php': '7.4',
        },
        'plugin_name': 'Akismet Anti-spam',
        'plugin_uri': 'https://akismet.com/',
        'admin_base_url': 'http://example.com/wp-admin/',
        'active': False,
        'colspan': 3,
        'can_update_plugins': True,
        'compatible_php': True,
        'update_php_url': 'https://wordpress.org/support/update-php/',
        'update_nonce_url': 'http://example.com/wp-admin/update.php?action=upgrade-plugin&amp;plugin=akismet/akismet.php&amp;_wpnonce=abc',
    },
    {
        'file': 'akismet/akismet.php',
        'response': {
            'id': 'w.org/plugins/akismet',
            'slug': 'akismet',
            'plugin': 'akismet/akismet.php',
            'new_version': '5.4',
            'url': 'https://wordpress.org/plugins/akismet/',
            'package': 'https://downloads.wordpress.org/plugin/akismet.5.4.zip',
            'requires_php': '99.0',
        },
        'plugin_name': 'Akismet Anti-spam',
        'plugin_uri': 'https://akismet.com/',
        'admin_base_url': 'http://example.com/wp-admin/',
        'active': False,
        'colspan': 3,
        'can_update_plugins': True,
        'compatible_php': False,
        'update_php_url': 'https://wordpress.org/support/update-php/',
        'update_nonce_url': 'http://example.com/wp-admin/update.php?action=upgrade-plugin&amp;plugin=akismet/akismet.php&amp;_wpnonce=abc',
    },
]

THEME_ROW_CASES = [
    {
        'theme_key': 'twentytwentyfive',
        'response': None,
        'stylesheet': 'twentytwentyfive',
        'theme_name': 'Twenty Twenty-Five',
        'admin_base_url': 'http://example.com/wp-admin/',
        'network_allowed': True,
        'colspan': 3,
        'can_update_themes': False,
        'can_update_core': False,
        'can_update_php': False,
        'compatible_wp': True,
        'compatible_php': True,
        'update_php_url': 'https://wordpress.org/support/update-php/',
        'update_nonce_url': '',
    },
    {
        'theme_key': 'twentytwentyfive',
        'response': {
            'theme': 'twentytwentyfive',
            'new_version': '2.0',
            'url': 'https://wordpress.org/themes/twentytwentyfive/',
            'package': '',
            'requires': '6.0',
            'requires_php': '7.4',
        },
        'stylesheet': 'twentytwentyfive',
        'theme_name': 'Twenty Twenty-Five',
        'admin_base_url': 'http://example.com/wp-admin/',
        'network_allowed': True,
        'colspan': 3,
        'can_update_themes': False,
        'can_update_core': False,
        'can_update_php': False,
        'compatible_wp': True,
        'compatible_php': True,
        'update_php_url': 'https://wordpress.org/support/update-php/',
        'update_nonce_url': '',
    },
    {
        'theme_key': 'twentytwentyfive',
        'response': {
            'theme': 'twentytwentyfive',
            'new_version': '2.0',
            'url': 'https://wordpress.org/themes/twentytwentyfive/',
            'package': '',
            'requires': '99.0',
            'requires_php': '7.4',
        },
        'stylesheet': 'twentytwentyfive',
        'theme_name': 'Twenty Twenty-Five',
        'admin_base_url': 'http://example.com/wp-admin/',
        'network_allowed': True,
        'colspan': 3,
        'can_update_themes': True,
        'can_update_core': True,
        'can_update_php': True,
        'compatible_wp': False,
        'compatible_php': True,
        'update_php_url': 'https://wordpress.org/support/update-php/',
        'update_nonce_url': '',
    },
]

GOLDENS = {
    'find_core_auto_update': ('wp-admin/includes/update.php', len(FIND_CORE_CASES)),
    'get_core_checksums': ('wp-admin/includes/update.php', len(CHECKSUMS_CASES)),
    'wp_plugin_update_row': ('wp-admin/includes/update.php', len(PLUGIN_ROW_CASES)),
    'wp_theme_update_row': ('wp-admin/includes/update.php', len(THEME_ROW_CASES)),
}


def programs_for(function):
    return {
        'find_core_auto_update': FIND_CORE_CASES,
        'get_core_checksums': CHECKSUMS_CASES,
        'wp_plugin_update_row': PLUGIN_ROW_CASES,
        'wp_theme_update_row': THEME_ROW_CASES,
    }[function]
