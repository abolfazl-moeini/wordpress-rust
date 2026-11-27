"""Differential vectors for all 5 classes in wp-includes/rest-api/fields/:
- WP_REST_Meta_Fields (17 methods)
- WP_REST_Comment_Meta_Fields (3 methods)
- WP_REST_Post_Meta_Fields (4 methods)
- WP_REST_Term_Meta_Fields (4 methods)
- WP_REST_User_Meta_Fields (3 methods)
"""

META_FIELDS_SRC = 'wp-includes/rest-api/fields/class-wp-rest-meta-fields.php'
COMMENT_META_SRC = 'wp-includes/rest-api/fields/class-wp-rest-comment-meta-fields.php'
POST_META_SRC = 'wp-includes/rest-api/fields/class-wp-rest-post-meta-fields.php'
TERM_META_SRC = 'wp-includes/rest-api/fields/class-wp-rest-term-meta-fields.php'
USER_META_SRC = 'wp-includes/rest-api/fields/class-wp-rest-user-meta-fields.php'

PROGRAMS = {
    # Suite 1: Subclass constructors & accessors, get_empty_value_for_type,
    # check_meta_is_array, default_additional_properties_to_false,
    # get_registered_fields, get_field_schema, register_field.
    'WP_REST_Meta_Fields::get_field_schema': [
        {
            'registrations': [],
            'ops': [
                ['subclass_info', 'custom', 'custom_obj', 'custom_rest'],
                ['subclass_info', 'comment', None, None],
                ['subclass_info', 'post', 'post', None],
                ['subclass_info', 'post', 'page', None],
                ['subclass_info', 'post', 'book', None],
                ['subclass_info', 'term', 'category', None],
                ['subclass_info', 'term', 'post_tag', None],
                ['subclass_info', 'term', 'genre', None],
                ['subclass_info', 'user', None, None],
                ['get_empty_value_for_type', 'string'],
                ['get_empty_value_for_type', 'boolean'],
                ['get_empty_value_for_type', 'integer'],
                ['get_empty_value_for_type', 'number'],
                ['get_empty_value_for_type', 'array'],
                ['get_empty_value_for_type', 'object'],
                ['get_empty_value_for_type', 'null'],
                ['get_empty_value_for_type', 'unknown'],
                ['get_empty_value_for_type', ''],
                ['get_empty_value_for_type', None],
                ['check_meta_is_array', {'a': 1}],
                ['check_meta_is_array', []],
                ['check_meta_is_array', ['x', 'y']],
                ['check_meta_is_array', 'not-an-array'],
                ['check_meta_is_array', 42],
                ['check_meta_is_array', True],
                ['check_meta_is_array', None],
                ['default_additional_properties_to_false', {
                    'type': 'object',
                    'properties': {
                        'title': {'type': 'string'},
                        'nested': {
                            'type': 'object',
                            'properties': {'count': {'type': 'integer'}},
                        },
                        'open_obj': {
                            'type': 'object',
                            'additionalProperties': True,
                        },
                        'list': {
                            'type': 'array',
                            'items': {
                                'type': 'object',
                                'properties': {'k': {'type': 'string'}},
                            },
                        },
                    },
                }],
            ],
        },
        {
            'registrations': [
                ['post', 'wprs_rmf_hidden', {'type': 'string', 'single': True, 'show_in_rest': False}],
                ['post', 'wprs_rmf_str', {'type': 'string', 'single': True, 'label': 'My String', 'description': 'Desc string', 'show_in_rest': True}],
                ['post', 'wprs_rmf_int_def', {'type': 'integer', 'single': True, 'default': 7, 'show_in_rest': True}],
                ['post', 'wprs_rmf_bool', {'type': 'boolean', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_num', {'type': 'number', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_multi', {'type': 'string', 'single': False, 'description': 'Multi tags', 'show_in_rest': True}],
                ['post', 'wprs_rmf_renamed', {
                    'type': 'object',
                    'single': True,
                    'show_in_rest': {
                        'name': 'custom_obj_field',
                        'schema': {
                            'type': 'object',
                            'properties': {
                                'a': {'type': 'string'},
                                'b': {'type': 'integer'},
                            },
                        },
                    },
                }],
                ['post', 'wprs_rmf_arr', {
                    'type': 'array',
                    'single': True,
                    'show_in_rest': {
                        'schema': {
                            'items': {'type': 'string'},
                        },
                    },
                }],
                ['post', 'wprs_rmf_invalid_type', {'type': 'bogus', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_post_only', {'object_subtype': 'post', 'type': 'string', 'single': True, 'default': 'post-def', 'show_in_rest': True}],
                ['post', 'wprs_rmf_page_only', {'object_subtype': 'page', 'type': 'integer', 'single': True, 'default': 99, 'show_in_rest': True}],
                ['post', 'wprs_rmf_str', {'object_subtype': 'page', 'type': 'string', 'single': True, 'description': 'Page override', 'show_in_rest': True}],
                ['comment', 'wprs_rmf_c_note', {'type': 'string', 'single': True, 'default': 'open', 'show_in_rest': True}],
                ['term', 'wprs_rmf_t_all', {'type': 'string', 'single': True, 'show_in_rest': True}],
                ['term', 'wprs_rmf_t_tag', {'object_subtype': 'post_tag', 'type': 'boolean', 'single': True, 'show_in_rest': True}],
                ['user', 'wprs_rmf_u_pref', {'type': 'integer', 'single': False, 'show_in_rest': True}],
            ],
            'ops': [
                ['get_registered_fields', 'post', 'post'],
                ['get_field_schema', 'post', 'post'],
                ['get_field_schema', 'post', 'page'],
                ['get_field_schema', 'comment', None],
                ['get_field_schema', 'term', 'category'],
                ['get_field_schema', 'term', 'post_tag'],
                ['get_field_schema', 'user', None],
                ['register_field', 'post', 'post'],
                ['register_field', 'comment', None],
                ['register_field', 'term', 'post_tag'],
                ['register_field', 'term', 'category'],
                ['register_field', 'user', None],
            ],
        },
    ],

    # Suite 2: prepare_value, prepare_value_for_response, get_value.
    'WP_REST_Meta_Fields::prepare_value': [
        {
            'registrations': [
                ['post', 'wprs_rmf_p_str', {'type': 'string', 'single': True, 'default': 'hello', 'show_in_rest': True}],
                ['post', 'wprs_rmf_p_int', {'type': 'integer', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_p_bool', {'type': 'boolean', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_p_num', {'type': 'number', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_p_multi', {'type': 'integer', 'single': False, 'show_in_rest': True}],
                ['post', 'wprs_rmf_p_custom_cb', {
                    'type': 'string',
                    'single': True,
                    'show_in_rest': {
                        'name': 'prepared_custom',
                        'prepare_callback': 'wprs_rmf_upper_prepare',
                    },
                }],
                ['post', 'wprs_rmf_p_no_cb', {
                    'type': 'integer',
                    'single': True,
                    'show_in_rest': {
                        'prepare_callback': False,
                    },
                }],
            ],
            'initial_meta': [
                ['post', 1, 'wprs_rmf_p_int', '42'],
                ['post', 1, 'wprs_rmf_p_bool', ''],
                ['post', 1, 'wprs_rmf_p_num', '3.25'],
                ['post', 1, 'wprs_rmf_p_multi', '10'],
                ['post', 1, 'wprs_rmf_p_multi', 'not-a-num'],
                ['post', 1, 'wprs_rmf_p_multi', ''],
                ['post', 1, 'wprs_rmf_p_custom_cb', 'alpha'],
                ['post', 1, 'wprs_rmf_p_no_cb', 'raw-string'],
            ],
            'ops': [
                ['prepare_value', 'abc', {'single': True, 'schema': {'type': 'string'}}],
                ['prepare_value', '', {'single': True, 'schema': {'type': 'boolean'}}],
                ['prepare_value', '1', {'single': True, 'schema': {'type': 'boolean'}}],
                ['prepare_value', '', {'single': True, 'schema': {'type': 'integer'}}],
                ['prepare_value', '19', {'single': True, 'schema': {'type': 'integer'}}],
                ['prepare_value', 'not-int', {'single': True, 'schema': {'type': 'integer'}}],
                ['prepare_value', '', {'single': True, 'schema': {'type': 'number'}}],
                ['prepare_value', '2.5', {'single': True, 'schema': {'type': 'number'}}],
                ['prepare_value', 'bad-num', {'single': True, 'schema': {'type': 'number'}}],
                ['prepare_value', '7', {'single': False, 'schema': {'type': 'array', 'items': {'type': 'integer'}}}],
                ['prepare_value', 'bad', {'single': False, 'schema': {'type': 'array', 'items': {'type': 'integer'}}}],
                ['prepare_value', 'b', {'single': True, 'schema': {'type': 'string', 'enum': ['a', 'b']}}],
                ['prepare_value', 'z', {'single': True, 'schema': {'type': 'string', 'enum': ['a', 'b']}}],
                ['prepare_value_for_response', 'hello', {'single': True, 'schema': {'type': 'string'}, 'prepare_callback': 'wprs_rmf_upper_prepare'}],
                ['prepare_value_for_response', 'untouched', {'single': True, 'schema': {'type': 'integer'}, 'prepare_callback': False}],
                ['prepare_value_for_response', '88', {'single': True, 'schema': {'type': 'integer'}, 'prepare_callback': '__default__'}],
                ['get_value', 'post', 'post', 1],
            ],
        },
        {
            'registrations': [
                ['comment', 'wprs_rmf_c_score', {'type': 'integer', 'single': True, 'default': 5, 'show_in_rest': True}],
                ['term', 'wprs_rmf_t_color', {'object_subtype': 'category', 'type': 'string', 'single': True, 'default': 'blue', 'show_in_rest': True}],
                ['user', 'wprs_rmf_u_flags', {'type': 'boolean', 'single': False, 'show_in_rest': True}],
            ],
            'initial_meta': [
                ['comment', 1, 'wprs_rmf_c_score', '12'],
                ['user', 1, 'wprs_rmf_u_flags', '1'],
                ['user', 1, 'wprs_rmf_u_flags', ''],
            ],
            'ops': [
                ['get_value', 'comment', None, 1],
                ['get_value', 'term', 'category', 1],
                ['get_value', 'user', None, 1],
            ],
        },
    ],

    # Suite 3: is_meta_value_same_as_stored_value, update_meta_value,
    # update_multi_meta_value, delete_meta_value, update_value.
    'WP_REST_Meta_Fields::update_value': [
        {
            'registrations': [
                ['post', 'wprs_rmf_u_str', {'type': 'string', 'single': True, 'default': 'def', 'show_in_rest': True}],
                ['post', 'wprs_rmf_u_int', {'type': 'integer', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_u_bool', {'type': 'boolean', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_u_num', {'type': 'number', 'single': True, 'show_in_rest': True}],
                ['post', 'wprs_rmf_u_obj', {
                    'type': 'object',
                    'single': True,
                    'show_in_rest': {
                        'schema': {
                            'type': 'object',
                            'properties': {
                                'k': {'type': 'string'},
                                'n': {'type': 'integer'},
                            },
                        },
                    },
                }],
                ['post', 'wprs_rmf_u_multi', {'type': 'string', 'single': False, 'show_in_rest': True}],
                ['post', 'wprs_rmf_u_locked', {'type': 'string', 'single': True, 'auth_callback': '__return_false', 'show_in_rest': True}],
                ['post', 'wprs_rmf_u_renamed', {'type': 'string', 'single': True, 'show_in_rest': {'name': 'alias_str'}}],
            ],
            'initial_meta': [
                ['post', 1, 'wprs_rmf_u_str', 'initial'],
                ['post', 1, 'wprs_rmf_u_int', '5'],
                ['post', 1, 'wprs_rmf_u_bool', '1'],
                ['post', 1, 'wprs_rmf_u_locked', 'keep'],
                ['post', 1, 'wprs_rmf_u_multi', 'a'],
                ['post', 1, 'wprs_rmf_u_multi', 'b'],
                ['post', 1, 'wprs_rmf_u_multi', 'b'],
            ],
            'ops': [
                # Direct is_meta_value_same_as_stored_value checks
                ['is_same', 'post', 'post', 'wprs_rmf_u_str', 'post', 'initial', 'initial'],
                ['is_same', 'post', 'post', 'wprs_rmf_u_str', 'post', 'initial', 'other'],
                ['is_same', 'post', 'post', 'wprs_rmf_u_int', 'post', '5', 5],
                ['is_same', 'post', 'post', 'wprs_rmf_u_int', 'post', '5', 6],
                ['is_same', 'post', 'post', 'wprs_rmf_u_bool', 'post', '1', True],
                ['is_same', 'post', 'post', 'wprs_rmf_u_bool', 'post', '', False],
                ['is_same', 'post', 'post', 'wprs_rmf_u_num', 'post', '2.5', 2.5],
                ['is_same', 'post', 'post', 'wprs_rmf_u_obj', 'post', {'k': 'x', 'n': 1}, {'k': 'x', 'n': 1}],
                ['is_same', 'post', 'post', 'wprs_rmf_u_obj', 'post', {'k': 'x', 'n': 1}, {'n': 1, 'k': 'x'}],

                # Logged-out permission checks (401)
                ['set_user', 0],
                ['update_meta_value', 'post', 'post', 1, 'wprs_rmf_u_str', 'wprs_rmf_u_str', 'initial'],
                ['update_meta_value', 'post', 'post', 1, 'wprs_rmf_u_str', 'wprs_rmf_u_str', 'changed'],
                ['update_multi_meta_value', 'post', 'post', 1, 'wprs_rmf_u_multi', 'wprs_rmf_u_multi', ['a', 'c']],
                ['delete_meta_value', 'post', 'post', 1, 'wprs_rmf_u_str', 'wprs_rmf_u_str'],

                # Logged-in admin checks (403 on locked, ok on unlocked)
                ['set_user', 1],
                ['update_meta_value', 'post', 'post', 1, 'wprs_rmf_u_locked', 'wprs_rmf_u_locked', 'keep'],
                ['update_meta_value', 'post', 'post', 1, 'wprs_rmf_u_locked', 'wprs_rmf_u_locked', 'try-change'],
                ['delete_meta_value', 'post', 'post', 1, 'wprs_rmf_u_locked', 'wprs_rmf_u_locked'],

                # Successful updates & reads
                ['update_value', 'post', 'post', 1, {
                    'wprs_rmf_u_str': 'updated',
                    'wprs_rmf_u_int': 99,
                    'wprs_rmf_u_bool': False,
                    'wprs_rmf_u_num': 4.5,
                    'wprs_rmf_u_obj': {'k': 'hello', 'n': 3},
                    'wprs_rmf_u_multi': ['a', 'b', 'c'],
                    'alias_str': "it's \\slashed\\",
                    'unregistered_ignored': 'ignored',
                }],
                ['get_value', 'post', 'post', 1],

                # Reset single to null, reset multi to []
                ['update_value', 'post', 'post', 1, {
                    'wprs_rmf_u_str': None,
                    'wprs_rmf_u_multi': [],
                }],
                ['get_value', 'post', 'post', 1],

                # Delete non-existent key succeeds
                ['delete_meta_value', 'post', 'post', 1, 'wprs_rmf_u_str', 'wprs_rmf_u_str'],

                # Validation errors + multi containing null + multiple accumulated errors
                ['update_value', 'post', 'post', 1, {
                    'wprs_rmf_u_int': 'not-an-integer',
                    'wprs_rmf_u_multi': ['ok', None],
                    'wprs_rmf_u_locked': 'denied',
                }],

                # Invalid stored value cannot be reset to null (wprs_rmf_u_int unstored -> '')
                ['delete_meta_value', 'post', 'post', 1, 'wprs_rmf_u_int', 'wprs_rmf_u_int'],
                ['update_value', 'post', 'post', 1, {'wprs_rmf_u_int': None}],

                # DB failure paths (via short-circuit filter returning false)
                ['update_meta_value_db_fail', 'post', 'post', 1, 'wprs_rmf_u_str', 'wprs_rmf_u_str', 'will-fail'],
                ['delete_meta_value_db_fail', 'post', 'post', 1, 'wprs_rmf_u_bool', 'wprs_rmf_u_bool'],
                ['update_multi_add_db_fail', 'post', 'post', 1, 'wprs_rmf_u_multi', 'wprs_rmf_u_multi', ['x']],
            ],
        },
        {
            'registrations': [
                ['comment', 'wprs_rmf_cm_tag', {'type': 'string', 'single': True, 'show_in_rest': True}],
                ['term', 'wprs_rmf_tm_rank', {'object_subtype': 'category', 'type': 'integer', 'single': True, 'show_in_rest': True}],
                ['user', 'wprs_rmf_um_list', {'type': 'string', 'single': False, 'show_in_rest': True}],
            ],
            'initial_meta': [],
            'ops': [
                ['set_user', 1],
                ['update_value', 'comment', None, 1, {'wprs_rmf_cm_tag': 'verified'}],
                ['get_value', 'comment', None, 1],
                ['update_value', 'term', 'category', 1, {'wprs_rmf_tm_rank': 10}],
                ['get_value', 'term', 'category', 1],
                ['update_value', 'user', None, 1, {'wprs_rmf_um_list': ['one', 'two']}],
                ['get_value', 'user', None, 1],
                ['update_value', 'user', None, 1, {'wprs_rmf_um_list': None}],
                ['get_value', 'user', None, 1],
            ],
        },
    ],
}

GOLDENS = {
    'WP_REST_Meta_Fields::get_field_schema': (META_FIELDS_SRC, len(PROGRAMS['WP_REST_Meta_Fields::get_field_schema'])),
    'WP_REST_Meta_Fields::prepare_value': (META_FIELDS_SRC, len(PROGRAMS['WP_REST_Meta_Fields::prepare_value'])),
    'WP_REST_Meta_Fields::update_value': (META_FIELDS_SRC, len(PROGRAMS['WP_REST_Meta_Fields::update_value'])),
}


def programs_for(function):
    return PROGRAMS[function]
