"""Golden corpus for Press This and check_plugin_dependencies Ajax handlers."""

GOLDEN_SCRIPT = 'harness/php/admin-ajax-misc-golden.php'

PROGRAMS = {
    'wp_ajax_press_this_save_post': [
        {},
    ],
    'wp_ajax_press_this_add_category': [
        {},
    ],
    'WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax': [
        {'valid_nonce': False, 'slug': 'akismet'},
        {'valid_nonce': True},
        {'valid_nonce': True, 'slug': ''},
        {'valid_nonce': True, 'slug': '0'},
        {'valid_nonce': True, 'slug': 'My_Custom-Plugin! 123'},
    ],
}

GOLDENS = {
    'wp_ajax_press_this_save_post': (
        'wp-includes/deprecated.php',
        len(PROGRAMS['wp_ajax_press_this_save_post']),
    ),
    'wp_ajax_press_this_add_category': (
        'wp-includes/deprecated.php',
        len(PROGRAMS['wp_ajax_press_this_add_category']),
    ),
    'WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax': (
        'wp-includes/class-wp-plugin-dependencies.php',
        len(PROGRAMS['WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax']),
    ),
}


def cases(function):
    return PROGRAMS[function]
