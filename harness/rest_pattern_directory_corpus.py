"""Golden corpus for WP_REST_Pattern_Directory_Controller::get_items."""

GOLDEN_SCRIPT = 'harness/php/rest-pattern-directory-golden.php'

CASES = [
    {
        'params': {},
        'locale': 'en_US',
        'wp_version': '7.1.4',
    },
    {
        'params': {'search': 'hero', 'per_page': 10, 'page': 2},
        'locale': 'en_US',
        'wp_version': '7.1.4',
    },
    {
        'params': {'category': 5, 'keyword': 11, 'order': 'asc', 'orderby': 'title'},
        'locale': 'en_US',
        'wp_version': '7.1.4',
    },
    {
        'params': {'slug': ['zeta-pattern', 'alpha-pattern'], 'offset': 4},
        'locale': 'en_US',
        'wp_version': '7.1.4',
    },
]

GOLDENS = {
    'WP_REST_Pattern_Directory_Controller::get_items': (
        'wp-includes/rest-api/endpoints/class-wp-rest-pattern-directory-controller.php',
        len(CASES),
    ),
}


def cases(function):
    assert function == 'WP_REST_Pattern_Directory_Controller::get_items'
    return CASES
