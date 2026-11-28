"""Differential vectors for 5 REST endpoint controllers:
- wp-includes/rest-api/endpoints/class-wp-rest-view-config-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-url-details-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-block-patterns-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-block-pattern-categories-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-navigation-fallback-controller.php
"""

VIEW_CONFIG_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-view-config-controller.php'
URL_DETAILS_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-url-details-controller.php'
BLOCK_PATTERNS_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-block-patterns-controller.php'
BLOCK_PATTERN_CATS_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-block-pattern-categories-controller.php'
NAV_FALLBACK_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-navigation-fallback-controller.php'

PROGRAMS = {
    # Suite 1: WP_REST_View_Config_Controller (17 symbols: class + 16 methods).
    'WP_REST_View_Config_Controller::get_items': [
        {
            'additional_fields': {
                'view-config': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra view-config field.',
                            'type': 'string',
                        },
                    },
                },
            },
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                ['get_view_base_schema'],
                ['get_column_style_schema'],
                ['get_table_layout_schema'],
                ['get_list_layout_schema'],
                ['get_combined_layout_schema'],
                ['get_grid_layout_schema'],
                ['get_form_layout_schema'],
                ['get_form_field_schema'],
                ['get_form_schema'],
                # get_required_capability across all branches
                ['get_required_capability', 'postType', 'post'],
                ['get_required_capability', 'postType', 'page'],
                ['get_required_capability', 'postType', 'wp_navigation'],
                ['get_required_capability', 'postType', 'revision'],
                ['get_required_capability', 'postType', 'nonexistent_type'],
                ['get_required_capability', 'taxonomy', 'category'],
                ['get_required_capability', 'taxonomy', 'post_tag'],
                ['get_required_capability', 'taxonomy', 'post_format'],
                ['get_required_capability', 'taxonomy', 'nonexistent_tax'],
                ['get_required_capability', 'root', 'site'],
                ['get_required_capability', 'custom_kind', 'anything'],
                # get_items_permissions_check across roles
                ['set_user', 0],
                ['get_items_permissions_check', 'postType', 'post'],
                ['get_items_permissions_check', 'postType', 'nonexistent_type'],
                ['get_items_permissions_check', 'taxonomy', 'nonexistent_tax'],
                ['get_items_permissions_check', 'root', 'site'],
                ['set_user', 6],  # subscriber (no edit_posts, no manage_options)
                ['get_items_permissions_check', 'postType', 'post'],
                ['get_items_permissions_check', 'root', 'site'],
                ['set_user', 3],  # author (edit_posts, no edit_pages, no manage_categories, no manage_options)
                ['get_items_permissions_check', 'postType', 'post'],
                ['get_items_permissions_check', 'postType', 'page'],
                ['get_items_permissions_check', 'taxonomy', 'category'],
                ['get_items_permissions_check', 'root', 'site'],
                ['get_items_permissions_check', 'custom_kind', 'foo'],
                ['set_user', 1],  # admin
                ['get_items_permissions_check', 'postType', 'post'],
                ['get_items_permissions_check', 'postType', 'page'],
                ['get_items_permissions_check', 'taxonomy', 'category'],
                ['get_items_permissions_check', 'root', 'site'],
                # cast_empty_objects directly across every branch
                ['cast_empty_objects', 'scalar', {'type': 'object'}],
                ['cast_empty_objects', [], {'type': 'object'}],
                ['cast_empty_objects', [], {'type': 'array', 'items': {'type': 'object'}}],
                ['cast_empty_objects', [[], {'a': []}], {'type': 'array', 'items': {'type': 'object', 'properties': {'a': {'type': 'object'}}}}],
                ['cast_empty_objects', {'keep': 1, 'empty_prop': [], 'extra_empty': []}, {
                    'type': 'object',
                    'properties': {'keep': {'type': 'integer'}, 'empty_prop': {'type': 'object'}},
                    'additionalProperties': {'type': 'object'},
                }],
                ['cast_empty_objects', [], {'oneOf': [{'type': 'string'}, {'type': 'object'}]}],
                ['cast_empty_objects', [], {'anyOf': [{'type': 'string'}, {'type': ['integer', 'object']}]}],
                ['cast_empty_objects', [], {'oneOf': [{'type': 'string'}, {'type': 'array'}]}],
                ['cast_empty_objects', {'a': []}, {'oneOf': [{'type': 'object', 'properties': {'a': {'type': 'object'}}}]}],
                # get_items end-to-end
                ['get_items', 'postType', 'post'],
                ['get_items', 'postType', 'page'],
                ['get_items', 'taxonomy', 'category'],
                ['get_items', 'custom_kind', 'widget_demo'],
            ],
        },
    ],

    # Suite 2: WP_REST_URL_Details_Controller (14 unported methods + 3 hooks + already-ported 3).
    'WP_REST_URL_Details_Controller::parse_url_details': [
        {
            'remote_pages': {
                'https://example.test/article': {
                    'code': 200,
                    'body': (
                        '<!doctype html><html>\n'
                        '<head>\n'
                        '  <meta charset="utf-8">\n'
                        '  <title>  Hello &amp; &#039;World&#039; <b>Bold</b>  </title>\n'
                        '  <link rel="shortcut icon" href="/assets/fav.ico">\n'
                        '  <meta name="description" content="A &quot;quoted&quot; <em>desc</em> &amp; more">\n'
                        '  <meta property="og:image" content="/img/hero.png">\n'
                        '</head>\n'
                        '<body><title>Body Title Ignored</title></body></html>'
                    ),
                },
                'https://example.test/og-fallback': {
                    'code': 200,
                    'body': (
                        '<html><head>'
                        '<title>OG Fallback</title>'
                        '<link href="data:image/png;base64,AAAA" rel="icon">'
                        '<meta content=\'Single "quoted" og desc\' name=\'og:description\'>'
                        '<meta content="https://cdn.example.test/pic.jpg" property="og:image:url">'
                        '</head><body>hi</body></html>'
                    ),
                },
                'https://example.test/not-found': {'code': 404, 'body': 'missing'},
                'https://example.test/empty-body': {'code': 200, 'body': ''},
                'https://example.test/wp-error': {'error': 'Connection failed'},
            },
            'additional_fields': {
                'url-details': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra url-details field.',
                            'type': 'string',
                            'context': ['view'],
                        },
                    },
                },
            },
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                # permissions_check across roles
                ['set_user', 0],
                ['permissions_check'],
                ['set_user', 6],  # subscriber
                ['permissions_check'],
                ['set_user', 3],  # author (edit_posts)
                ['permissions_check'],
                ['set_user', 1],  # admin
                ['permissions_check'],
                # Direct helper method checks
                ['build_cache_key_for_url', 'https://example.test/article'],
                ['get_cache', 'g_url_details_response_missing_key'],
                ['set_cache', 'g_url_details_response_direct_test', '<html><head><title>Cached</title></head></html>', False],
                ['get_cache', 'g_url_details_response_direct_test'],
                ['set_cache', 'g_url_details_response_ttl_test', 'cached_ttl', True],
                ['get_cache', 'g_url_details_response_ttl_test'],
                # get_document_head edge cases (including WP substr quirk when <head is offset!)
                ['get_document_head', '<html><head><title>A</title></head><body>B</body></html>'],
                ['get_document_head', '<!doctype html><html><head><title>Offset</title></head><body><p>Body</p></body></html>'],
                ['get_document_head', '<head><title>NoClose</title><body class="x">Body</body>'],
                ['get_document_head', '<head><title>Neither</title>'],
                ['get_document_head', '<html><body>NoHead</body></html>'],
                # get_meta_with_content_elements & get_metadata_from_meta_element
                ['get_meta_with_content_elements', '<head><meta name="description" content="Hello > world"><meta property=\'og:image\' content=\'/a.png\'></head>'],
                ['get_meta_with_content_elements', '<head><title>NoMetas</title></head>'],
                ['get_metadata_from_meta_element', '<head><meta name="description" content="  Desc <b>One</b>  "><meta property="og:image:url" content="/img/b.png"></head>', 'name', '(?:description|og:description)'],
                ['get_metadata_from_meta_element', '<head><meta name="description" content="  Desc <b>One</b>  "><meta property="og:image:url" content="/img/b.png"></head>', 'property', '(?:og:image|og:image:url)'],
                ['get_metadata_from_meta_element', '<head></head>', 'name', 'description'],
                # get_title, get_icon, get_description, get_image, prepare_metadata_for_output
                ['prepare_metadata_for_output', '  Foo &amp; &quot;Bar&#039;s&quot; <script>x()</script><b>Baz</b>  '],
                ['get_title', '<head><title>  My &amp; <i>Title</i>  </title></head>'],
                ['get_title', '<head><title></title></head>'],
                ['get_title', '<head></head>'],
                ['get_icon', '<head><link rel="icon" href="/fav.png"></head>', 'https://example.test/sub/page'],
                ['get_icon', '<head><link rel="icon shortcut" href="icons/a.ico"></head>', 'https://example.test/sub/page'],
                ['get_icon', '<head><link rel="icon" href="data:image/svg+xml;utf8,abc"></head>', 'https://example.test/sub/page'],
                ['get_icon', '<head><link rel="stylesheet" href="/app.css"></head>', 'https://example.test/'],
                ['get_description', '<head><meta name="description" content="First &amp; <b>best</b>"></head>'],
                ['get_description', '<head><meta name="og:description" content="OG &quot;desc&quot;"></head>'],
                ['get_description', '<head></head>'],
                ['get_image', '<head><meta property="og:image" content="/uploads/pic.png"></head>', 'https://example.test/blog/post'],
                ['get_image', '<head><meta property="og:image:url" content="https://cdn.example.test/x.webp"></head>', 'https://example.test/'],
                ['get_image', '<head></head>', 'https://example.test/'],
                # get_remote_url (200, 404, empty body, WP_Error, with http_request_args hook)
                ['get_remote_url', 'https://example.test/article', True],
                ['get_remote_url', 'https://example.test/not-found', False],
                ['get_remote_url', 'https://example.test/empty-body', False],
                ['get_remote_url', 'https://example.test/wp-error', False],
                # parse_url_details end-to-end: invalid url, cache miss (+hooks), cache hit, og fallback, error
                ['parse_url_details', '', False, False],
                ['parse_url_details', '///', False, False],
                ['parse_url_details', 'https://example.test/article/', True, True],
                ['parse_url_details', 'https://example.test/article', False, True],
                ['parse_url_details', 'https://example.test/og-fallback', False, False],
                ['parse_url_details', 'https://example.test/not-found', False, False],
            ],
        },
    ],

    # Suite 3: WP_REST_Block_Patterns_Controller (8 symbols: class + 7 methods).
    'WP_REST_Block_Patterns_Controller::get_items': [
        {
            'patterns': [
                [
                    'wprs/inner',
                    {
                        'title': 'Inner Pattern',
                        'description': 'Nested inner pattern.',
                        'content': '<!-- wp:paragraph --><p>Inner text</p><!-- /wp:paragraph -->',
                        'categories': ['buttons'],
                        'source': 'theme',
                    },
                ],
                [
                    'wprs/hero',
                    {
                        'title': 'Hero Banner',
                        'description': 'Hero with legacy categories and nested pattern.',
                        'content': '<!-- wp:group -->\n<div class="wp-block-group"><!-- wp:pattern {"slug":"wprs/inner"} /--></div>\n<!-- /wp:group -->',
                        'viewportWidth': 1200,
                        'inserter': True,
                        'categories': ['buttons', 'columns', 'query', 'featured'],
                        'keywords': ['hero', 'banner'],
                        'blockTypes': ['core/group'],
                        'postTypes': ['post', 'page'],
                        'templateTypes': ['home'],
                        'source': 'core',
                    },
                ],
                [
                    'wprs/recursive',
                    {
                        'title': 'Self Recursive',
                        'content': '<!-- wp:paragraph --><p>Before</p><!-- /wp:paragraph --><!-- wp:pattern {"slug":"wprs/recursive"} /-->',
                        'categories': ['text'],
                        'inserter': False,
                    },
                ],
            ],
            'additional_fields': {
                'block-pattern': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra pattern field.',
                            'type': 'string',
                            'context': ['view', 'edit'],
                        },
                    },
                },
            },
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                # permissions across roles
                ['set_user', 0],
                ['get_items_permissions_check'],
                ['set_user', 6],
                ['get_items_permissions_check'],
                ['set_user', 3],
                ['get_items_permissions_check'],
                ['set_user', 1],
                ['get_items_permissions_check'],
                # migrate_pattern_categories directly
                ['migrate_pattern_categories', {'name': 'a', 'categories': ['buttons', 'columns', 'query', 'custom']}],
                ['migrate_pattern_categories', {'name': 'b'}],
                # prepare_item_for_response with _fields, context, extra fields
                ['prepare_item_for_response', 'wprs/hero', {}],
                ['prepare_item_for_response', 'wprs/hero', {'_fields': 'name,title,viewport_width,source'}],
                ['prepare_item_for_response', 'wprs/hero', {'context': 'embed', 'add_extra': True}],
                ['prepare_item_for_response', 'wprs/hero', {'context': 'view', 'add_extra': True}],
                # get_items end-to-end
                ['get_items', {}],
                ['get_items', {'_fields': 'name,categories,content'}],
            ],
        },
    ],

    # Suite 4: WP_REST_Block_Pattern_Categories_Controller (3 unported + 3 already-ported methods).
    'WP_REST_Block_Pattern_Categories_Controller::get_item_schema': [
        {
            'categories': [
                ['wprs-featured', {'label': 'Featured', 'description': 'Featured patterns.'}],
                ['wprs-minimal', {'label': 'Minimal'}],
            ],
            'additional_fields': {
                'block-pattern-category': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra category field.',
                            'type': 'string',
                            'context': ['view'],
                        },
                    },
                },
            },
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                ['set_user', 0],
                ['get_items_permissions_check'],
                ['set_user', 6],
                ['get_items_permissions_check'],
                ['set_user', 3],
                ['get_items_permissions_check'],
                ['set_user', 1],
                ['get_items_permissions_check'],
                ['get_items', 'HEAD', {}],
                ['get_items', 'GET', {}],
                ['get_items', 'GET', {'_fields': 'name,label'}],
                ['prepare_item_for_response', {'name': 'wprs-featured', 'label': 'Featured', 'description': 'Featured patterns.'}, {'add_extra': True}],
            ],
        },
    ],

    # Suite 5: WP_REST_Navigation_Fallback_Controller (8 symbols: class + 7 methods).
    'WP_REST_Navigation_Fallback_Controller::get_item': [
        {
            'nav_post_id': 92401,
            'additional_fields': {
                'navigation-fallback': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra fallback field.',
                            'type': 'string',
                            'context': ['view'],
                        },
                    },
                },
            },
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                # permissions across roles and contexts
                ['set_user', 0],
                ['get_item_permissions_check', {}],
                ['set_user', 6],  # subscriber
                ['get_item_permissions_check', {}],
                ['set_user', 3],  # author (has edit_posts, lacks edit_theme_options)
                ['get_item_permissions_check', {}],
                ['set_user', 1],  # admin
                ['get_item_permissions_check', {}],
                ['get_item_permissions_check', {'context': 'edit'}],
                # prepare_links and prepare_item_for_response
                ['prepare_links', 92401],
                ['prepare_item_for_response', 92401, {}],
                ['prepare_item_for_response', 92401, {'_fields': 'id'}],
                ['prepare_item_for_response', 92401, {'_fields': 'id,_links'}],
                ['prepare_item_for_response', 92401, {'add_extra': True}],
                ['prepare_item_for_response', 92401, {'context': 'embed', 'add_extra': True}],
                # get_item: missing fallback vs existing fallback
                ['get_item_missing', {}],
                ['get_item_existing', {}],
                ['get_item_existing', {'_fields': 'id'}],
            ],
        },
    ],
}

GOLDENS = {
    'WP_REST_View_Config_Controller::get_items': (
        VIEW_CONFIG_SRC,
        len(PROGRAMS['WP_REST_View_Config_Controller::get_items']),
    ),
    'WP_REST_URL_Details_Controller::parse_url_details': (
        URL_DETAILS_SRC,
        len(PROGRAMS['WP_REST_URL_Details_Controller::parse_url_details']),
    ),
    'WP_REST_Block_Patterns_Controller::get_items': (
        BLOCK_PATTERNS_SRC,
        len(PROGRAMS['WP_REST_Block_Patterns_Controller::get_items']),
    ),
    'WP_REST_Block_Pattern_Categories_Controller::get_item_schema': (
        BLOCK_PATTERN_CATS_SRC,
        len(PROGRAMS['WP_REST_Block_Pattern_Categories_Controller::get_item_schema']),
    ),
    'WP_REST_Navigation_Fallback_Controller::get_item': (
        NAV_FALLBACK_SRC,
        len(PROGRAMS['WP_REST_Navigation_Fallback_Controller::get_item']),
    ),
}


def programs_for(function):
    return PROGRAMS[function]
