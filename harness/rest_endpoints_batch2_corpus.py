"""Differential vectors for 5 REST endpoint controllers:
- wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-run-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-list-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-font-collections-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-icon-collections-controller.php
- wp-includes/rest-api/endpoints/class-wp-rest-icons-controller.php
"""

ABILITIES_RUN_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-run-controller.php'
ABILITIES_LIST_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-list-controller.php'
FONT_COLLECTIONS_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-font-collections-controller.php'
ICON_COLLECTIONS_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-icon-collections-controller.php'
ICONS_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-icons-controller.php'

PROGRAMS = {
    # Suite 1: WP_REST_Abilities_V1_Run_Controller (12 symbols: class + 11 methods).
    'WP_REST_Abilities_V1_Run_Controller::execute_ability': [
        {
            'abilities': [
                {
                    'name': 'demo/read-echo',
                    'label': 'Read Echo',
                    'description': 'Echoes typed input.',
                    'category': 'site',
                    'input_schema': {
                        'type': 'object',
                        'properties': {
                            'count': {'type': 'integer'},
                            'flag': {'type': 'boolean'},
                            'tags': {'type': 'array', 'items': {'type': 'string'}},
                        },
                        'additionalProperties': False,
                        'default': {'count': 1, 'flag': False},
                    },
                    'output_schema': {
                        'type': 'object',
                        'additionalProperties': True,
                    },
                    'meta': {
                        'annotations': {
                            'readonly': True,
                            'destructive': False,
                            'idempotent': True,
                        },
                        'public': True,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'echo',
                },
                {
                    'name': 'demo/update-item',
                    'label': 'Update Item',
                    'description': 'Updates an item.',
                    'category': 'site',
                    'input_schema': {
                        'type': 'object',
                        'properties': {
                            'title': {'type': 'string'},
                        },
                        'required': ['title'],
                    },
                    'output_schema': {'type': 'object', 'additionalProperties': True},
                    'meta': {
                        'annotations': {
                            'readonly': False,
                            'destructive': False,
                            'idempotent': False,
                        },
                        'show_in_rest': True,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'echo',
                },
                {
                    'name': 'demo/delete-item',
                    'label': 'Delete Item',
                    'description': 'Deletes an item idempotently.',
                    'category': 'site',
                    'input_schema': {
                        'type': 'object',
                        'properties': {
                            'id': {'type': 'integer'},
                        },
                    },
                    'output_schema': {'type': 'object', 'additionalProperties': True},
                    'meta': {
                        'annotations': {
                            'readonly': False,
                            'destructive': True,
                            'idempotent': True,
                        },
                        'show_in_rest': True,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'echo',
                },
                {
                    'name': 'demo/destructive-non-idempotent',
                    'label': 'Destructive Non-Idempotent',
                    'description': 'Requires POST because idempotent is false.',
                    'category': 'site',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {
                            'readonly': False,
                            'destructive': True,
                            'idempotent': False,
                        },
                        'show_in_rest': True,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'fixed_ok',
                },
                {
                    'name': 'demo/hidden-ability',
                    'label': 'Hidden Ability',
                    'description': 'Not exposed in REST.',
                    'category': 'site',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True},
                        'show_in_rest': False,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'fixed_ok',
                },
                {
                    'name': 'demo/deny-bool',
                    'label': 'Deny Bool',
                    'description': 'Permission callback returns false.',
                    'category': 'site',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True},
                        'show_in_rest': True,
                    },
                    'perm_mode': 'deny_bool',
                    'exec_mode': 'fixed_ok',
                },
                {
                    'name': 'demo/deny-error',
                    'label': 'Deny Error',
                    'description': 'Permission callback returns WP_Error.',
                    'category': 'site',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True},
                        'show_in_rest': True,
                    },
                    'perm_mode': 'deny_error',
                    'exec_mode': 'fixed_ok',
                },
                {
                    'name': 'demo/exec-error',
                    'label': 'Exec Error',
                    'description': 'Execute callback returns WP_Error.',
                    'category': 'site',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True},
                        'show_in_rest': True,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'error',
                },
                {
                    'name': 'demo/unique-ints',
                    'label': 'Unique Ints',
                    'description': 'Tests uniqueItems coercion collision.',
                    'category': 'site',
                    'input_schema': {
                        'type': 'array',
                        'items': {'type': 'integer'},
                        'uniqueItems': True,
                    },
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True},
                        'show_in_rest': True,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'echo',
                },
                {
                    'name': 'demo/nested-unique',
                    'label': 'Nested Unique',
                    'description': 'Tests nested uniqueItems collision in object.',
                    'category': 'site',
                    'input_schema': {
                        'type': 'object',
                        'properties': {
                            'nums': {
                                'type': 'array',
                                'items': {'type': 'integer'},
                                'uniqueItems': True,
                            },
                        },
                    },
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True},
                        'show_in_rest': True,
                    },
                    'perm_mode': 'allow',
                    'exec_mode': 'echo',
                },
            ],
            'ops': [
                ['register_routes'],
                ['get_run_args'],
                ['get_run_schema'],
                # validate_request_method across all annotation combinations
                ['validate_request_method', 'GET', {'readonly': True}],
                ['validate_request_method', 'POST', {'readonly': True}],
                ['validate_request_method', 'DELETE', {'destructive': True, 'idempotent': True}],
                ['validate_request_method', 'POST', {'destructive': True, 'idempotent': True}],
                ['validate_request_method', 'POST', {'destructive': True, 'idempotent': False}],
                ['validate_request_method', 'DELETE', {'destructive': True, 'idempotent': False}],
                ['validate_request_method', 'POST', {}],
                ['validate_request_method', 'GET', {}],
                # ensure_error_status directly
                ['ensure_error_status', 'no_data', 400],
                ['ensure_error_status', 'array_without_status', 400],
                ['ensure_error_status', 'array_with_status', 400],
                # input_contains_error directly
                ['input_contains_error', 'scalar'],
                ['input_contains_error', 'flat_array'],
                ['input_contains_error', 'direct_error'],
                ['input_contains_error', 'nested_error'],
                # get_input_from_request directly
                ['get_input_from_request', 'GET', {'input': {'count': '5'}}, None],
                ['get_input_from_request', 'DELETE', {'input': {'id': '9'}}, None],
                ['get_input_from_request', 'POST', {'input': 'ignored_query'}, {'input': {'title': 'hi'}}],
                ['get_input_from_request', 'POST', {}, {}],
                # sanitize_input_for_ability & coerce_input_to_schema
                ['sanitize_input_for_ability', 'demo/missing', {'count': '7'}],
                ['sanitize_input_for_ability', 'demo/read-echo', None],
                ['sanitize_input_for_ability', 'demo/destructive-non-idempotent', {'a': 1}],
                ['sanitize_input_for_ability', 'demo/read-echo', {'count': '42', 'flag': 'true', 'tags': 'x,y'}],
                ['sanitize_input_for_ability', 'demo/read-echo', {'count': 'not-an-int'}],
                ['sanitize_input_for_ability', 'demo/read-echo', {'count': '1', 'extra': 'bad'}],
                ['sanitize_input_for_ability', 'demo/unique-ints', ['01', '1']],
                ['sanitize_input_for_ability', 'demo/unique-ints', ['1', '2']],
                ['sanitize_input_for_ability', 'demo/nested-unique', {'nums': ['01', '1']}],
                ['sanitize_input_for_ability', 'demo/nested-unique', {'nums': ['1', '2']}],
                ['coerce_input_to_schema', 'demo/read-echo', {'count': '7', 'flag': '0'}],
                # check_ability_permissions across roles & error cases
                ['set_user', 0],
                ['check_ability_permissions', 'GET', 'demo/missing', {}, None],
                ['check_ability_permissions', 'GET', 'demo/hidden-ability', {}, None],
                ['check_ability_permissions', 'POST', 'demo/read-echo', {}, None],
                ['check_ability_permissions', 'GET', 'demo/read-echo', {}, None],
                ['check_ability_permissions', 'GET', 'demo/read-echo', {'input': {'count': 'bad'}}, None],
                ['check_ability_permissions', 'POST', 'demo/destructive-non-idempotent', {}, {'input': 'unexpected'}],
                ['check_ability_permissions', 'POST', 'demo/destructive-non-idempotent', {}, {}],
                ['check_ability_permissions', 'GET', 'demo/deny-bool', {}, None],
                ['check_ability_permissions', 'GET', 'demo/deny-error', {}, None],
                ['set_user', 1],
                ['check_ability_permissions', 'GET', 'demo/deny-bool', {}, None],
                ['check_ability_permissions', 'GET', 'demo/deny-error', {}, None],
                ['check_ability_permissions', 'POST', 'demo/update-item', {}, {'input': {'title': 'Hello'}}],
                ['check_ability_permissions', 'DELETE', 'demo/delete-item', {'input': {'id': 7}}, None],
                # normalize_input filter returning WP_Error without & with status
                ['check_ability_permissions_norm_err', 'GET', 'demo/read-echo', 'no_status'],
                ['check_ability_permissions_norm_err', 'GET', 'demo/read-echo', 'with_status_422'],
                # execute_ability
                ['execute_ability', 'GET', 'demo/missing', {}, None],
                ['execute_ability', 'GET', 'demo/read-echo', {}, None],
                ['execute_ability', 'GET', 'demo/read-echo', {'input': {'count': 3, 'flag': True}}, None],
                ['execute_ability', 'POST', 'demo/update-item', {}, {'input': {'title': 'Updated'}}],
                ['execute_ability', 'GET', 'demo/hidden-ability', {}, None],
                ['execute_ability', 'GET', 'demo/exec-error', {}, None],
            ],
        },
    ],

    # Suite 2: WP_REST_Abilities_V1_List_Controller (10 symbols: class + 8 methods + 1 hook).
    'WP_REST_Abilities_V1_List_Controller::get_items': [
        {
            'additional_fields': {
                'ability': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb2_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra ability field.',
                            'type': 'string',
                            'context': ['view', 'edit'],
                        },
                    },
                },
            },
            'abilities': [
                {
                    'name': 'alpha/first',
                    'label': 'Alpha First',
                    'description': 'First alpha ability.',
                    'category': 'site',
                    'input_schema': {
                        'type': 'object',
                        'properties': {
                            'q': {'type': 'string', 'required': True, 'x_custom_dropped': 'drop'},
                            'opt': {'type': 'integer', 'required': False},
                        },
                        'default': [],
                    },
                    'output_schema': {
                        'type': 'object',
                        'properties': {
                            'ok': {'type': 'boolean', 'required': True},
                        },
                    },
                    'meta': {
                        'annotations': {'readonly': True, 'destructive': False, 'idempotent': True},
                        'public': True,
                        'mcp': {'public': True},
                    },
                },
                {
                    'name': 'alpha/second',
                    'label': 'Alpha Second',
                    'description': 'Second alpha ability.',
                    'category': 'user',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': False, 'destructive': False, 'idempotent': False},
                        'show_in_rest': True,
                    },
                },
                {
                    'name': 'beta/third',
                    'label': 'Beta Third',
                    'description': 'Third beta ability.',
                    'category': 'site',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True, 'destructive': False, 'idempotent': True},
                        'show_in_rest': True,
                        'mcp': {'public': False},
                    },
                },
                {
                    'name': 'alpha/hidden',
                    'label': 'Alpha Hidden',
                    'description': 'Hidden from REST.',
                    'category': 'site',
                    'input_schema': {},
                    'output_schema': {},
                    'meta': {
                        'annotations': {'readonly': True},
                        'show_in_rest': False,
                    },
                },
            ],
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                ['get_collection_params', False],
                ['get_collection_params', True],
                # permissions
                ['set_user', 0],
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 6],  # subscriber has read
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 1],  # admin
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                # get_items filtering, pagination, HEAD, context, _fields
                ['get_items', 'GET', {'page': 1, 'per_page': 50}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 2}, False],
                ['get_items', 'GET', {'page': 2, 'per_page': 2}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 50, 'category': 'site'}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 50, 'namespace': 'alpha'}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 50, 'meta': {'mcp': {'public': True}}}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 50, 'meta': {'show_in_rest': False}}, False],
                ['get_items', 'HEAD', {'page': 1, 'per_page': 2}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 50, 'context': 'embed'}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 50, '_fields': 'name,label'}, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 50, '_fields': 'name,_links'}, True],
                # get_item
                ['get_item', 'alpha/first', {}, False],
                ['get_item', 'alpha/first', {'context': 'embed'}, False],
                ['get_item', 'alpha/first', {'_fields': 'name,label'}, False],
                ['get_item', 'alpha/first', {'_embed': '1', '_fields': 'name,_embedded'}, False],
                ['get_item', 'alpha/hidden', {}, False],
                ['get_item', 'alpha/missing', {}, False],
                # prepare_item_for_response directly
                ['prepare_item_for_response', 'alpha/first', {'context': 'view'}, True],
            ],
        },
    ],

    # Suite 3: WP_REST_Font_Collections_Controller (12 symbols: class + 9 methods + 2 hooks).
    'WP_REST_Font_Collections_Controller::get_items': [
        {
            'additional_fields': {
                'font-collection': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb2_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra font-collection field.',
                            'type': 'string',
                            'context': ['view', 'edit', 'embed'],
                        },
                    },
                },
            },
            'collections': [
                {
                    'slug': 'google-fonts',
                    'name': 'Google Fonts',
                    'description': 'Install from Google Fonts.',
                    'font_families': [
                        {'font_family_settings': {'name': 'Open Sans', 'slug': 'open-sans', 'fontFamily': '"Open Sans", sans-serif'}},
                    ],
                    'categories': [
                        {'name': 'Sans Serif', 'slug': 'sans-serif'},
                    ],
                },
                {
                    'slug': 'broken-fonts',
                    'error': {
                        'code': 'font_collection_decode_error',
                        'message': 'Error decoding font collection.',
                    },
                },
                {
                    'slug': 'custom-fonts',
                    'name': 'Custom Fonts',
                    'description': 'Custom curated fonts.',
                    'font_families': [
                        {'font_family_settings': {'name': 'Mono', 'slug': 'mono', 'fontFamily': 'monospace'}},
                    ],
                    'categories': [],
                },
            ],
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                ['get_collection_params', False],
                ['get_collection_params', True],
                # permissions across roles
                ['set_user', 0],
                ['get_items_permissions_check'],
                ['set_user', 6],  # subscriber
                ['get_items_permissions_check'],
                ['set_user', 3],  # editor (no edit_theme_options)
                ['get_items_permissions_check'],
                ['set_user', 1],  # admin
                ['get_items_permissions_check'],
                # prepare_links directly
                ['prepare_links', 'google-fonts'],
                # get_items pagination, skipping broken collection, HEAD, invalid page, hook
                ['get_items', 'GET', {'page': 1, 'per_page': 10}, False, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 2}, False, False],
                ['get_items', 'GET', {'page': 2, 'per_page': 2}, False, False],
                ['get_items', 'GET', {'page': 99, 'per_page': 2}, False, False],
                ['get_items', 'HEAD', {'page': 1, 'per_page': 2}, False, False],
                ['get_items', 'GET', {'page': 1, 'per_page': 10}, True, True],
                # get_item found, not found, broken (500), _fields=slug on broken (skips get_data!), HEAD, hook
                ['get_item', 'GET', 'google-fonts', {}, False, False],
                ['get_item', 'GET', 'google-fonts', {'_fields': 'slug,name'}, False, False],
                ['get_item', 'GET', 'google-fonts', {'_fields': 'slug,_links'}, True, True],
                ['get_item', 'HEAD', 'google-fonts', {}, False, True],
                ['get_item', 'HEAD', 'google-fonts', {'_fields': 'slug'}, False, True],
                ['get_item', 'GET', 'broken-fonts', {}, False, False],
                ['get_item', 'GET', 'broken-fonts', {'_fields': 'slug'}, False, False],
                ['get_item', 'HEAD', 'broken-fonts', {}, False, False],
                ['get_item', 'GET', 'missing-fonts', {}, False, False],
                # empty library pagination edge case (page=2 when total_items=0 -> empty response, prev clamped to 0)
                ['get_items_empty', 'GET', {'page': 2, 'per_page': 10}],
            ],
        },
    ],

    # Suite 4: WP_REST_Icon_Collections_Controller (8 unported methods + full controller).
    'WP_REST_Icon_Collections_Controller::get_items': [
        {
            'additional_fields': {
                'icon-collection': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb2_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra icon-collection field.',
                            'type': 'string',
                            'context': ['view', 'edit', 'embed'],
                        },
                    },
                },
            },
            'icon_collections': [
                {
                    'slug': 'core',
                    'label': 'WordPress',
                    'description': 'Default icon collection.',
                },
                {
                    'slug': 'custom-pack',
                    'label': 'Custom Pack',
                    'description': 'A custom collection.',
                },
            ],
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                ['get_collection_params'],
                # permissions across roles
                ['set_user', 0],
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 6],  # subscriber (no edit_posts)
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 3],  # editor (has edit_posts)
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 1],  # admin
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                # get_icon_collection
                ['get_icon_collection', 'core'],
                ['get_icon_collection', 'custom-pack'],
                ['get_icon_collection', 'missing'],
                # get_items & get_item
                ['get_items', {}, False],
                ['get_items', {'_fields': 'slug,label'}, False],
                ['get_items', {}, True],
                ['get_item', 'core', {}, False],
                ['get_item', 'custom-pack', {'_fields': 'slug'}, False],
                ['get_item', 'missing', {}, False],
                # prepare_item_for_response with missing optional description
                ['prepare_item_for_response', {'slug': 'bare', 'label': 'Bare'}, {}, False],
            ],
        },
    ],

    # Suite 5: WP_REST_Icons_Controller (7 unported methods + full controller).
    'WP_REST_Icons_Controller::get_icon': [
        {
            'additional_fields': {
                'icon': {
                    'wprs_extra': {
                        'get_callback': 'wprs_reb2_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra icon field.',
                            'type': 'string',
                            'context': ['view', 'edit', 'embed'],
                        },
                    },
                },
            },
            'icon_collections': [
                {'slug': 'core', 'label': 'WordPress', 'description': 'Default icon collection.'},
                {'slug': 'custom', 'label': 'Custom', 'description': 'Custom icons.'},
            ],
            'icons': [
                {
                    'name': 'core/arrow-left',
                    'label': 'Arrow Left',
                    'content': '<svg viewbox="0 0 24 24"><path d="M1 1"/></svg>',
                    'collection': 'core',
                },
                {
                    'name': 'core/check',
                    'label': 'Checkmark',
                    'content': '<svg viewbox="0 0 24 24"><path d="M2 2"/></svg>',
                    'collection': 'core',
                },
                {
                    'name': 'custom/star',
                    'label': 'Gold Star',
                    'content': '<svg viewbox="0 0 24 24"><path d="M3 3"/></svg>',
                    'collection': 'custom',
                },
            ],
            'ops': [
                ['register_routes'],
                ['get_item_schema', False],
                ['get_item_schema', True],
                ['get_public_item_schema', True],
                ['get_collection_params'],
                # permissions across roles
                ['set_user', 0],
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 6],  # subscriber
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 3],  # editor
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                ['set_user', 1],  # admin
                ['get_items_permissions_check'],
                ['get_item_permissions_check'],
                # get_icon
                ['get_icon', 'core/arrow-left'],
                ['get_icon', 'custom/star'],
                ['get_icon', 'core/missing'],
                # get_items (all, collection-scoped, missing collection, search name, search label, search '0')
                ['get_items', {}, False],
                ['get_items', {'collection': 'core'}, False],
                ['get_items', {'collection': 'custom'}, False],
                ['get_items', {'collection': 'nonexistent'}, False],
                ['get_items', {'search': 'arrow'}, False],
                ['get_items', {'search': 'GOLD'}, False],
                ['get_items', {'search': '0'}, False],
                ['get_items', {'collection': 'core', 'search': 'check'}, False],
                ['get_items', {'_fields': 'name,collection'}, False],
                ['get_items', {}, True],
                # get_item
                ['get_item', 'core/check', {}, False],
                ['get_item', 'custom/star', {'_fields': 'name,label'}, False],
                ['get_item', 'core/missing', {}, False],
                # prepare_item_for_response directly
                ['prepare_item_for_response', {'name': 'core/check', 'label': 'Checkmark', 'content': '<svg/>', 'collection': 'core'}, {}, True],
            ],
        },
    ],
}

# Self-registering: harness/runner.py discovers this corpus by GOLDEN_SCRIPT.
GOLDEN_SCRIPT = 'harness/php/rest-endpoints-batch2-golden.php'

GOLDENS = {
    'WP_REST_Abilities_V1_Run_Controller::execute_ability': (
        ABILITIES_RUN_SRC,
        len(PROGRAMS['WP_REST_Abilities_V1_Run_Controller::execute_ability']),
    ),
    'WP_REST_Abilities_V1_List_Controller::get_items': (
        ABILITIES_LIST_SRC,
        len(PROGRAMS['WP_REST_Abilities_V1_List_Controller::get_items']),
    ),
    'WP_REST_Font_Collections_Controller::get_items': (
        FONT_COLLECTIONS_SRC,
        len(PROGRAMS['WP_REST_Font_Collections_Controller::get_items']),
    ),
    'WP_REST_Icon_Collections_Controller::get_items': (
        ICON_COLLECTIONS_SRC,
        len(PROGRAMS['WP_REST_Icon_Collections_Controller::get_items']),
    ),
    'WP_REST_Icons_Controller::get_icon': (
        ICONS_SRC,
        len(PROGRAMS['WP_REST_Icons_Controller::get_icon']),
    ),
}


def programs_for(function):
    return PROGRAMS[function]
