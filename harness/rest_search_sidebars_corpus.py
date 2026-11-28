"""Differential vectors for:
- wp-includes/rest-api/search/ (WP_REST_Search_Handler, WP_REST_Post_Search_Handler,
  WP_REST_Term_Search_Handler, WP_REST_Post_Format_Search_Handler)
- wp-includes/rest-api/endpoints/class-wp-rest-search-controller.php (WP_REST_Search_Controller)
- wp-includes/rest-api/endpoints/class-wp-rest-sidebars-controller.php (WP_REST_Sidebars_Controller)
"""

SEARCH_HANDLER_SRC = 'wp-includes/rest-api/search/class-wp-rest-search-handler.php'
SEARCH_CTRL_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-search-controller.php'
SIDEBARS_CTRL_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-sidebars-controller.php'

PROGRAMS = {
    # Suite 1: All 4 classes in wp-includes/rest-api/search/ + their 3 query hooks.
    'WP_REST_Search_Handler::search_items': [
        {
            # Post search handler + custom search handler base contract.
            'extra_post_types': [
                ['wprs_book', {'public': True, 'show_in_rest': True, 'supports': ['title', 'editor']}],
                ['wprs_notitle', {'public': True, 'show_in_rest': True, 'supports': ['editor']}],
                ['wprs_norest', {'public': True, 'show_in_rest': False, 'supports': ['title']}],
                ['wprs_priv', {'public': False, 'show_in_rest': True, 'supports': ['title']}],
            ],
            'posts': [
                {'id': 91001, 'post_type': 'post', 'post_title': 'WprsTok Alpha Post', 'post_name': 'wprstok-alpha', 'post_date': '2026-01-03 10:00:00'},
                {'id': 91002, 'post_type': 'page', 'post_title': 'WprsTok Beta Page', 'post_name': 'wprstok-beta', 'post_date': '2026-01-02 10:00:00'},
                {'id': 91003, 'post_type': 'post', 'post_title': 'WprsTok Protected', 'post_name': 'wprstok-protected', 'post_password': 'pw', 'post_date': '2026-01-01 10:00:00'},
                {'id': 91004, 'post_type': 'wprs_notitle', 'post_title': 'WprsTok NoTitle', 'post_name': 'wprstok-notitle', 'post_date': '2026-01-04 10:00:00'},
                {'id': 91005, 'post_type': 'wprs_norest', 'post_title': 'WprsTok NoRest', 'post_name': 'wprstok-norest', 'post_date': '2026-01-05 10:00:00'},
            ],
            'ops': [
                ['custom_handler_info', 'custom_obj', ['sub_a', 'sub_b']],
                ['post_handler_info'],
                ['post_protected_title_format'],
                ['post_search_items', {'subtype': ['any'], 'search': 'WprsTok', 'page': 1, 'per_page': 10, 'include': [91001, 91002, 91003, 91004]}, False],
                ['post_search_items', {'subtype': ['post'], 'search': 'WprsTok', 'page': 1, 'per_page': 10, 'include': [91001, 91002, 91003], 'exclude': [91003]}, False],
                ['post_search_items', {'subtype': ['any'], 'search': 'WprsTok', 'page': 1, 'per_page': 10, 'include': [91001, 91002]}, True],
                ['post_prepare_item', 91001, ['id', 'title', 'url', 'type', 'subtype']],
                ['post_prepare_item', 91001, ['id', 'title']],
                ['post_prepare_item', 91002, ['id', 'title', 'url', 'type', 'subtype']],
                ['post_prepare_item', 91003, ['id', 'title', 'type', 'subtype']],
                ['post_prepare_item', 91004, ['id', 'title', 'type', 'subtype']],
                ['post_prepare_item_links', 91001],
                ['post_prepare_item_links', 91002],
                ['post_prepare_item_links', 91005],
                ['post_detect_rest_item_route', 91001],
                ['post_detect_rest_item_route', 91005],
            ],
        },
        {
            # Term search handler + Post format search handler.
            'extra_taxonomies': [
                ['wprs_genre', {'public': True, 'show_in_rest': True}],
                ['wprs_norest_tax', {'public': True, 'show_in_rest': False}],
                ['wprs_priv_tax', {'public': False, 'show_in_rest': True}],
            ],
            'terms': [
                {'term_id': 91201, 'taxonomy': 'category', 'name': 'WprsTerm Alpha', 'slug': 'wprsterm-alpha'},
                {'term_id': 91202, 'taxonomy': 'post_tag', 'name': 'WprsTerm Beta', 'slug': 'wprsterm-beta'},
                {'term_id': 91203, 'taxonomy': 'wprs_genre', 'name': 'WprsTerm Gamma', 'slug': 'wprsterm-gamma'},
                {'term_id': 91204, 'taxonomy': 'wprs_norest_tax', 'name': 'WprsTerm NoRest', 'slug': 'wprsterm-norest'},
            ],
            'post_formats': ['aside', 'gallery', 'video'],
            'ops': [
                ['term_handler_info'],
                ['term_search_items', {'subtype': ['any'], 'search': 'WprsTerm', 'page': 1, 'per_page': 10, 'include': [91201, 91202, 91203]}, False],
                ['term_search_items', {'subtype': ['category'], 'search': 'WprsTerm', 'page': 1, 'per_page': 10, 'include': [91201, 91202]}, False],
                ['term_search_items', {'subtype': ['any'], 'search': 'NoSuchWprsTermXYZ', 'page': 1, 'per_page': 10}, False],
                ['term_search_items', {'subtype': ['any'], 'search': 'WprsTerm', 'page': 1, 'per_page': 10, 'include': [91201, 91202]}, True],
                ['term_prepare_item', 91201, ['id', 'title', 'url', 'type']],
                ['term_prepare_item', 91202, ['id', 'title']],
                ['term_prepare_item', 91203, ['id', 'title', 'type']],
                ['term_prepare_item_links', 91201],
                ['term_prepare_item_links', 91202],
                ['term_prepare_item_links', 91204],
                ['format_handler_info'],
                ['format_search_items', {'page': 1, 'per_page': 10}, False],
                ['format_search_items', {'search': 'gal', 'page': 1, 'per_page': 10}, False],
                ['format_search_items', {'search': 'VIDEO', 'page': 1, 'per_page': 10}, False],
                ['format_search_items', {'search': 'nope_xyz', 'page': 1, 'per_page': 10}, False],
                ['format_search_items', {'page': 2, 'per_page': 1}, False],
                ['format_search_items', {'search': 'ignored', 'page': 1, 'per_page': 10}, True],
                ['format_prepare_item', 'aside', ['id', 'title', 'url', 'type']],
                ['format_prepare_item', 'gallery', ['id', 'title']],
                ['format_prepare_item', 'unknown-fmt', ['id', 'title', 'url', 'type']],
                ['format_prepare_item_links', 'aside'],
            ],
        },
    ],
    # Suite 2: WP_REST_Search_Controller (constructor, register_routes, permissions, schema,
    # collection params, sanitize_subtypes, get_search_handler, prepare_item_for_response, get_items).
    'WP_REST_Search_Controller::get_item_schema': [
        {
            'posts': [
                {'id': 91101, 'post_type': 'post', 'post_title': 'WprsCtrl First', 'post_name': 'wprsctrl-first', 'post_date': '2026-01-03 10:00:00'},
                {'id': 91102, 'post_type': 'page', 'post_title': 'WprsCtrl Second', 'post_name': 'wprsctrl-second', 'post_date': '2026-01-02 10:00:00'},
            ],
            'terms': [
                {'term_id': 91251, 'taxonomy': 'category', 'name': 'WprsCtrl Cat', 'slug': 'wprsctrl-cat'},
            ],
            'post_formats': ['aside', 'video'],
            'additional_fields': {
                'search-result': {
                    'wprs_extra': {
                        'get_callback': 'wprs_rss_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra search field.',
                            'type': 'string',
                            'context': ['view'],
                        },
                    },
                },
            },
            'ops': [
                ['construct_with_invalid'],
                ['register_routes'],
                ['get_items_permission_check'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                ['get_collection_params'],
                ['get_search_handler', 'post'],
                ['get_search_handler', 'term'],
                ['get_search_handler', 'post-format'],
                ['get_search_handler', 'bogus'],
                ['get_search_handler', ''],
                ['get_search_handler', None],
                ['sanitize_subtypes', 'any', 'post'],
                ['sanitize_subtypes', 'post,any', 'post'],
                ['sanitize_subtypes', 'post,page', 'post'],
                ['sanitize_subtypes', 'post,category', 'post'],
                ['sanitize_subtypes', 'post,category', 'term'],
                ['sanitize_subtypes', ['POST', 'Page', 'post'], 'post'],
                ['sanitize_subtypes', 'bogus_sub', 'post'],
                ['sanitize_subtypes', 'post', 'bogus_type'],
                ['prepare_item_for_response', 91101, {'type': 'post'}, False],
                ['prepare_item_for_response', 91101, {'type': 'post', '_fields': 'id,title'}, False],
                ['prepare_item_for_response', 91101, {'type': 'post', '_fields': 'title,_links'}, False],
                ['prepare_item_for_response', 91101, {'type': 'post', 'context': 'embed'}, True],
                ['prepare_item_for_response', 91101, {'type': 'post', 'context': 'view'}, True],
                ['prepare_item_for_response', 91101, {'type': 'bogus'}, False],
                ['get_items', 'GET', {'type': 'post', 'subtype': ['any'], 'search': 'WprsCtrl', 'include': [91101, 91102], 'page': 1, 'per_page': 1}],
                ['get_items', 'GET', {'type': 'post', 'subtype': ['any'], 'search': 'WprsCtrl', 'include': [91101, 91102], 'page': 2, 'per_page': 1}],
                ['get_items', 'HEAD', {'type': 'post', 'subtype': ['any'], 'search': 'WprsCtrl', 'include': [91101, 91102], 'page': 1, 'per_page': 1}],
                ['get_items', 'GET', {'type': 'post', 'subtype': ['any'], 'search': 'WprsCtrl', 'include': [91101, 91102], 'page': 5, 'per_page': 1}],
                ['get_items', 'GET', {'type': 'post-format', 'page': 5, 'per_page': 1}],
                ['get_items', 'GET', {'type': 'bogus', 'subtype': ['any'], 'page': 1, 'per_page': 10}],
                ['get_items_bad_handler'],
            ],
        },
    ],
    # Suite 3: WP_REST_Sidebars_Controller (all 15 methods + class + 2 hooks).
    'WP_REST_Sidebars_Controller::get_items': [
        {
            'sidebars': [
                {
                    'id': 'sidebar-1',
                    'name': 'Primary Sidebar',
                    'description': 'Widgets in <b>primary</b> <script>bad()</script> area.',
                    'class': 'primary-cls',
                    'before_widget': '<li id="%1$s">',
                    'after_widget': '</li>',
                    'before_title': '<h2>',
                    'after_title': '</h2>',
                    'show_in_rest': False,
                },
                {
                    'id': 'sidebar-pub',
                    'name': 'Public Sidebar',
                    'description': 'Public area.',
                    'class': 'pub-cls',
                    'before_widget': '<div>',
                    'after_widget': '</div>',
                    'before_title': '<h3>',
                    'after_title': '</h3>',
                    'show_in_rest': True,
                },
            ],
            'registered_widgets': ['text-2', 'search-2', 'categories-2'],
            'sidebars_widgets': {
                'wp_inactive_widgets': ['categories-2'],
                'sidebar-1': ['text-2', 'ghost-99'],
                'sidebar-pub': ['search-2'],
                'array_version': 3,
            },
            'additional_fields': {
                'sidebar': {
                    'wprs_sb_extra': {
                        'get_callback': 'wprs_rss_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra sidebar field.',
                            'type': 'string',
                            'context': ['view', 'edit'],
                        },
                    },
                },
            },
            'ops': [
                ['controller_meta'],
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['check_read_permission', {'id': 'a', 'show_in_rest': True}],
                ['check_read_permission', {'id': 'a', 'show_in_rest': False}],
                ['check_read_permission', {'id': 'a'}],
                ['get_sidebar', 'sidebar-1'],
                ['get_sidebar', 'wp_inactive_widgets'],
                ['get_sidebar', 'missing-sb'],
                ['retrieve_widgets_once'],
                # Permissions across anonymous (0), subscriber (6), admin (1)
                ['set_user', 0],
                ['do_permissions_check'],
                ['update_item_permissions_check'],
                ['get_item_permissions_check', 'sidebar-1'],
                ['get_item_permissions_check', 'sidebar-pub'],
                ['get_item_permissions_check', 'missing-sb'],
                ['get_items_permissions_check', True],
                ['get_items_permissions_check', False],
                ['set_user', 6],
                ['do_permissions_check'],
                ['update_item_permissions_check'],
                ['get_item_permissions_check', 'sidebar-1'],
                ['get_items_permissions_check', False],
                ['set_user', 1],
                ['do_permissions_check'],
                ['update_item_permissions_check'],
                ['get_item_permissions_check', 'sidebar-1'],
                ['get_item_permissions_check', 'missing-sb'],
                ['get_items_permissions_check', False],
                # Reads: HEAD, anonymous public-only, admin full, block vs classic theme
                ['get_items', 'HEAD', True, {}],
                ['set_user', 0],
                ['get_items', 'GET', True, {}],
                ['set_user', 1],
                ['get_items', 'GET', True, {}],
                ['get_items', 'GET', False, {}],
                ['get_item', 'GET', True, 'sidebar-1', {}],
                ['get_item', 'GET', False, 'sidebar-1', {}],
                ['get_item', 'GET', True, 'wp_inactive_widgets', {}],
                ['get_item', 'GET', True, 'missing-sb', {}],
                ['get_item', 'GET', True, 'sidebar-1', {'_fields': 'id,name,widgets'}],
                ['get_item', 'GET', True, 'sidebar-1', {'_fields': 'id,_links'}],
                ['get_item', 'GET', True, 'sidebar-1', {'add_extra': True}],
                ['prepare_links', {'id': 'sidebar-1'}],
                ['prepare_item_with_filter', 'GET', 'sidebar-1'],
                ['prepare_item_with_filter', 'HEAD', 'sidebar-1'],
                # Writes: move search-2 into sidebar-1 (evicts text-2 to inactive, removes search-2 from sidebar-pub)
                ['update_item', 'sidebar-1', ['search-2'], True],
                # Write without widgets param still fires rest_save_sidebar and keeps assignments
                ['update_item', 'sidebar-pub', None, True],
            ],
        },
    ],
}

GOLDENS = {
    'WP_REST_Search_Handler::search_items': (
        SEARCH_HANDLER_SRC,
        len(PROGRAMS['WP_REST_Search_Handler::search_items']),
    ),
    'WP_REST_Search_Controller::get_item_schema': (
        SEARCH_CTRL_SRC,
        len(PROGRAMS['WP_REST_Search_Controller::get_item_schema']),
    ),
    'WP_REST_Sidebars_Controller::get_items': (
        SIDEBARS_CTRL_SRC,
        len(PROGRAMS['WP_REST_Sidebars_Controller::get_items']),
    ),
}


def programs_for(function):
    return PROGRAMS[function]
