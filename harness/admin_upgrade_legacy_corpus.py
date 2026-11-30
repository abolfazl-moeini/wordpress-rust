"""Golden corpus for remaining wp-admin/includes/upgrade.php functions."""

GOLDEN_SCRIPT = 'harness/php/admin-upgrade-legacy-golden.php'

PERMALINK_CASES = [
    {
        'current_structure': '/%postname%/',
        'pingback_url': 'http://example.com/xmlrpc.php',
        'probe_headers': {},
    },
    {
        'current_structure': '',
        'pingback_url': 'http://example.com/xmlrpc.php',
        'probe_headers': {},
    },
    {
        'current_structure': '',
        'pingback_url': 'http://example.com/xmlrpc.php',
        'probe_headers': {
            '/%year%/%monthnum%/%day%/%postname%/': 'http://example.com/xmlrpc.php',
        },
    },
]

SITE_THEME_CASES = [
    {'op': 'oldschool_missing'},
    {'op': 'oldschool_valid'},
    {'op': 'from_default'},
    {'op': 'make_site_theme_existing'},
]

LEGACY_100_230_CASES = [
    {
        'step': '100',
        'titles': ['Hello World!', 'A & B Test'],
        'rating_image': 'wp-links/links-images/star.gif',
    },
    {'step': '101'},
    {'step': '110', 'time_difference': 2.5, 'server_tz_offset': 0},
    {
        'step': '130',
        'active_plugins_raw': "hello.php\nakismet/akismet.php\n",
        'slashed': r"It\'s a \"test\"",
    },
    {'step': '160'},
    {'step': '210'},
    {'step': '230', 'slugs': ['news', 'tech', 'news', 'news', 'tech']},
]

LEGACY_250_460_CASES = [
    {'step': 'thresholds', 'db_version': 6000},
    {'step': 'thresholds', 'db_version': 9000},
    {'step': 'thresholds', 'db_version': 12000},
    {'step': '290', 'db_version': 11000, 'depth': 1, 'thread_comments': 1},
    {'step': '290', 'db_version': 12000, 'depth': 1, 'thread_comments': 1},
    {'step': '350', 'names': ['post', 'my-custom-type', 'category', 'my-tax-slug']},
    {'step': 'cron_clear', 'hook': 'wp_auto_updates_maybe_update'},
    {'step': 'cron_clear', 'hook': 'wp_maybe_auto_update'},
    {'step': '430_comments', 'col_type': 'byte', 'col_length': 65535},
    {'step': '430_comments', 'col_type': 'char', 'col_length': 65535},
    {'step': '440_roles'},
    {'step': '460_uninstall'},
    {
        'step': 'network',
        'db_version': 11000,
        'opts': {
            'wpmu_sitewide_plugins': {'a/a.php': 1},
            'deactivated_sitewide_plugins': {'b/b.php': 1},
            'allowed_themes': {'Twenty Twenty-Five': True},
            'illegal_names': ['www web root admin'],
            'site_meta_supported': '1',
        },
        'themes': {'twentytwentyfive': 'Twenty Twenty-Five', 'other': 'Other'},
    },
]

GOLDENS = {
    'wp_install_maybe_enable_pretty_permalinks': (
        'wp-admin/includes/upgrade.php',
        len(PERMALINK_CASES),
    ),
    'make_site_theme': (
        'wp-admin/includes/upgrade.php',
        len(SITE_THEME_CASES),
    ),
    'upgrade_100': (
        'wp-admin/includes/upgrade.php',
        len(LEGACY_100_230_CASES),
    ),
    'upgrade_250': (
        'wp-admin/includes/upgrade.php',
        len(LEGACY_250_460_CASES),
    ),
}


def programs_for(function):
    return {
        'wp_install_maybe_enable_pretty_permalinks': PERMALINK_CASES,
        'make_site_theme': SITE_THEME_CASES,
        'upgrade_100': LEGACY_100_230_CASES,
        'upgrade_250': LEGACY_250_460_CASES,
    }[function]
