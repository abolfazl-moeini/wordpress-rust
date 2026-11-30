"""Golden corpus for WP_REST_Edit_Site_Export_Controller::export."""

GOLDEN_SCRIPT = 'harness/php/rest-edit-site-export-golden.php'

CASES = [
    {
        'op': 'ignored_paths',
        'paths': [
            '.DS_Store',
            '.svn/entries',
            '.git/config',
            '.hg/store',
            '.bzr/branch',
            'node_modules/pkg/index.js',
            'vendor/autoload.php',
            'templates/home.html',
            'parts/header.html',
            'theme.json',
            'style.css',
            'assets/fonts/font.woff2',
            'subdir/.git/config',
        ],
    },
    {
        'op': 'strip_theme_attr',
        'content': (
            '<!-- wp:template-part {"slug":"header","theme":"twentytwentyfive","tagName":"header"} /-->\n'
            '<!-- wp:group {"layout":{"type":"constrained"}} -->\n'
            '<div class="wp-block-group">'
            '<!-- wp:template-part {"slug":"sidebar","theme":"twentytwentyfive"} /-->'
            '<!-- wp:paragraph {"theme":"keep-me"} --><p>Hello</p><!-- /wp:paragraph -->'
            '</div>\n'
            '<!-- /wp:group -->\n'
            '<!-- wp:template-part {"slug":"footer"} /-->'
        ),
    },
    {
        'op': 'export_zip',
        'stylesheet': 'twentytwentyfive',
        'wp_version': '7.1.4',
        'user_theme_json': None,
    },
    {
        'op': 'export_zip',
        'stylesheet': 'twentytwentyfive',
        'wp_version': '7.1.4',
        'user_theme_json': {
            'version': 3,
            'isGlobalStylesUserThemeJSON': True,
            'styles': {
                'color': {
                    'background': '#123456',
                    'text': '#f0f0f0',
                },
            },
            'settings': {
                'color': {
                    'custom': False,
                },
            },
        },
    },
]

GOLDENS = {
    'WP_REST_Edit_Site_Export_Controller::export': (
        'wp-includes/rest-api/endpoints/class-wp-rest-edit-site-export-controller.php',
        len(CASES),
    ),
}


def programs_for(function):
    assert function == 'WP_REST_Edit_Site_Export_Controller::export'
    return CASES
