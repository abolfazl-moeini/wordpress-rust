"""Differential vectors for WP_REST_Controller (23 methods), remaining WP_REST_Server (8 methods),
and remaining wp-includes/rest-api.php debug-header functions (3 functions) — 34 symbols total."""

CONTROLLER_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php'
SERVER_SRC = 'wp-includes/rest-api/class-wp-rest-server.php'
REST_API_SRC = 'wp-includes/rest-api.php'

SAMPLE_SCHEMA = {
    'title': 'widget_item',
    'type': 'object',
    'properties': {
        'id': {
            'description': 'Unique identifier.',
            'type': 'integer',
            'context': ['view', 'edit', 'embed'],
            'readonly': True,
        },
        'title': {
            'description': 'Item title.',
            'type': 'string',
            'context': ['view', 'edit', 'embed'],
            'required': True,
            'default': 'Untitled',
            'arg_options': {
                'sanitize_callback': 'sanitize_text_field',
                'default': 'Custom Default',
            },
        },
        'secret': {
            'description': 'Admin-only field.',
            'type': 'string',
            'context': ['edit'],
            'arg_options': {
                'required': True,
            },
        },
        'meta': {
            'description': 'Nested object.',
            'type': 'object',
            'context': ['view', 'edit'],
            'properties': {
                'color': {'type': 'string'},
                'size': {'type': 'integer'},
            },
        },
    },
}

PROGRAMS = {
    'WP_REST_Controller::register_routes': [
        {
            'ops': [
                ['register_routes'],
                ['get_items_permissions_check'],
                ['get_items'],
                ['get_item_permissions_check'],
                ['get_item'],
                ['create_item_permissions_check'],
                ['create_item'],
                ['update_item_permissions_check'],
                ['update_item'],
                ['delete_item_permissions_check'],
                ['delete_item'],
                ['prepare_item_for_database'],
                ['prepare_item_for_response'],
            ],
        },
    ],
    'WP_REST_Controller::get_item_schema': [
        {
            'base_schema': {},
            'additional_fields': {},
            'ops': [
                ['get_item_schema'],
                ['get_public_item_schema'],
                ['get_object_type'],
                ['get_context_param', {}],
                ['get_context_param', {'default': 'view'}],
                ['get_collection_params'],
                ['get_endpoint_args_for_item_schema', 'POST'],
                ['get_endpoint_args_for_item_schema', 'PUT'],
                ['sanitize_slug', 'Hello World!'],
                ['sanitize_slug', '  Foo---Bar_Baz  '],
                ['sanitize_slug', 'Café & Tea 2026'],
                ['sanitize_slug', ''],
                ['sanitize_slug', '0'],
            ],
        },
        {
            'base_schema': SAMPLE_SCHEMA,
            'additional_fields': {
                'widget_item': {
                    'extra_text': {
                        'get_callback': 'wprs_rc_get_field',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra field.',
                            'type': 'string',
                            'context': ['view', 'edit'],
                            'arg_options': {'sanitize_callback': 'sanitize_key'},
                        },
                    },
                    'schemaless': {
                        'get_callback': 'wprs_rc_get_field',
                        'update_callback': None,
                        'schema': None,
                    },
                },
            },
            'ops': [
                ['get_item_schema'],
                ['get_public_item_schema'],
                ['get_object_type'],
                ['get_context_param', {}],
                ['get_context_param', {'default': 'view'}],
                ['get_collection_params'],
                ['get_endpoint_args_for_item_schema', 'POST'],
                ['get_endpoint_args_for_item_schema', 'PUT'],
                ['get_endpoint_args_for_item_schema', 'PATCH'],
                ['get_fields_for_response', {}],
                ['get_fields_for_response', {'context': 'embed'}],
                ['get_fields_for_response', {'context': 'view', '_embed': '1'}],
                ['get_fields_for_response', {'_fields': 'title,meta.color,nonexistent'}],
                ['get_fields_for_response', {'_fields': '  _links , secret '}],
                ['get_fields_for_response', {'context': 'embed', '_fields': 'title,secret'}],
                ['get_fields_for_response', {'_fields': ''}],
            ],
        },
    ],
    'WP_REST_Controller::add_additional_fields_schema': [
        {
            'base_schema': SAMPLE_SCHEMA,
            'additional_fields': {
                'widget_item': {
                    'computed': {
                        'get_callback': 'wprs_rc_get_field',
                        'update_callback': 'wprs_rc_update_ok',
                        'schema': {'type': 'string', 'context': ['view', 'edit']},
                    },
                    'write_only': {
                        'get_callback': None,
                        'update_callback': 'wprs_rc_update_ok',
                        'schema': {'type': 'integer', 'context': ['edit']},
                    },
                    'failing': {
                        'get_callback': 'wprs_rc_get_field',
                        'update_callback': 'wprs_rc_update_err',
                        'schema': None,
                    },
                },
                'other_type': {
                    'other_field': {
                        'get_callback': 'wprs_rc_get_field',
                        'update_callback': None,
                        'schema': {'type': 'boolean'},
                    },
                },
            },
            'ops': [
                ['get_additional_fields', None],
                ['get_additional_fields', 'other_type'],
                ['get_additional_fields', 'missing_type'],
                ['add_additional_fields_schema', {'title': 'other_type', 'properties': {'id': {'type': 'integer'}}}],
                ['add_additional_fields_schema', {'properties': {'id': {'type': 'integer'}}}],
                ['add_additional_fields_to_object', {'id': 7, 'title': 'Hi'}, {}],
                ['add_additional_fields_to_object', {'id': 7, 'title': 'Hi'}, {'_fields': 'title,computed'}],
                ['add_additional_fields_to_object', {'id': 7, 'title': 'Hi'}, {'context': 'embed'}],
                ['update_additional_fields_for_object', {'id': 7}, {}],
                ['update_additional_fields_for_object', {'id': 7}, {'computed': 'newval', 'write_only': 42}],
                ['update_additional_fields_for_object', {'id': 7}, {'computed': 'first', 'failing': 'boom', 'write_only': 99}],
            ],
        },
        {
            'base_schema': {},
            'additional_fields': {
                'widget_item': {
                    'computed': {
                        'get_callback': 'wprs_rc_get_field',
                        'update_callback': None,
                        'schema': {'type': 'string'},
                    },
                },
            },
            'ops': [
                ['get_additional_fields', None],
                ['get_additional_fields', 'widget_item'],
                ['add_additional_fields_to_object', {'id': 1}, {}],
                ['update_additional_fields_for_object', {'id': 1}, {'computed': 'x'}],
            ],
        },
    ],
    'WP_REST_Server::send_header': [
        {
            'ops': [
                ['send_header', 'X-WP-Total', '42'],
                ['send_header', 'X-Whitespace', "line1\r\n\t  line2\x0c\x0bline3"],
                ['send_headers', {'X-Alpha': 'one', 'X-Beta': "two\nthree"}],
                ['send_header', 'x-alpha', 'replaced'],
                ['remove_header', 'X-Beta'],
                ['remove_header', ''],
                ['set_status', 201],
                ['set_status', 404],
                ['set_status', 999],
            ],
        },
        {
            'ops': [
                ['send_headers', {'Cache-Control': 'no-cache', 'X-Test': 'v1'}],
                ['remove_header', 'x-test'],
                ['remove_header', 'Nonexistent'],
                ['set_status', 418],
            ],
        },
    ],
    'WP_REST_Server::envelope_response': [
        {
            'ops': [
                ['envelope_response', {'id': 1, 'name': 'Alpha'}, 200, {'X-Custom': 'yes'}, [], False, None],
                ['envelope_response', {'id': 2}, 201, {'Location': 'http://example.org/2'}, [
                    ['collection', 'http://example.org/items', {}],
                    ['https://api.w.org/featuredmedia', 'http://example.org/media/9', {'embeddable': True}],
                ], False, None],
                ['envelope_response', {'id': 3}, 404, {}, [], False, {'extra': 'filtered'}],
                ['json_error', 'rest_forbidden', 'Sorry, not allowed.', None],
                ['json_error', 'rest_bad_request', 'Invalid input', 400],
                ['json_error', 'rest_not_found', 'Missing', 404],
                ['get_json_last_error', 'none'],
                ['get_json_last_error', 'depth'],
                ['get_json_last_error', 'syntax'],
                ['get_json_last_error', 'ctrl'],
                ['get_json_last_error', 'state'],
                ['get_json_last_error', 'utf8'],
                ['get_json_last_error', 'inf'],
                ['get_raw_data', None, '{"hello":"world"}'],
                ['get_raw_data', 'preset-body', 'ignored-input'],
                ['get_raw_data', '', 'ignored-empty-preset'],
            ],
        },
    ],
    'rest_handle_deprecated_function': [
        {
            'wp_debug': True,
            'headers_sent': False,
            'ops': [
                ['deprecated_function', 'old_fn', 'new_fn', '6.0.0'],
                ['deprecated_function', 'old_fn', '', '6.1.0'],
                ['deprecated_function', 'old_fn', '0', '6.2.0'],
                ['deprecated_argument', 'my_fn', 'Use bar instead.', '5.9.0'],
                ['deprecated_argument', 'my_fn', '', '5.9.0'],
                ['deprecated_argument', 'my_fn', '0', '5.9.0'],
                ['doing_it_wrong', 'bad_fn', 'Missing arg.', '6.3.0'],
                ['doing_it_wrong', 'bad_fn', 'Missing arg.', ''],
                ['doing_it_wrong', 'bad_fn', 'Missing arg.', None],
                ['doing_it_wrong', 'bad_fn', 'Missing arg.', '0'],
            ],
        },
        {
            'wp_debug': False,
            'headers_sent': False,
            'ops': [
                ['deprecated_function', 'old_fn', 'new_fn', '6.0.0'],
                ['deprecated_argument', 'my_fn', 'Use bar instead.', '5.9.0'],
                ['doing_it_wrong', 'bad_fn', 'Missing arg.', '6.3.0'],
            ],
        },
    ],
}

GOLDENS = {
    'WP_REST_Controller::register_routes': (CONTROLLER_SRC, len(PROGRAMS['WP_REST_Controller::register_routes'])),
    'WP_REST_Controller::get_item_schema': (CONTROLLER_SRC, len(PROGRAMS['WP_REST_Controller::get_item_schema'])),
    'WP_REST_Controller::add_additional_fields_schema': (CONTROLLER_SRC, len(PROGRAMS['WP_REST_Controller::add_additional_fields_schema'])),
    'WP_REST_Server::send_header': (SERVER_SRC, len(PROGRAMS['WP_REST_Server::send_header'])),
    'WP_REST_Server::envelope_response': (SERVER_SRC, len(PROGRAMS['WP_REST_Server::envelope_response'])),
    'rest_handle_deprecated_function': (REST_API_SRC, len(PROGRAMS['rest_handle_deprecated_function'])),
}


def programs_for(function):
    return PROGRAMS[function]
