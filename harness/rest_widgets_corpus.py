"""Differential vectors for:
- wp-includes/rest-api/endpoints/class-wp-rest-widgets-controller.php (WP_REST_Widgets_Controller)
- wp-includes/rest-api/endpoints/class-wp-rest-widget-types-controller.php (WP_REST_Widget_Types_Controller)
"""

WIDGETS_CTRL_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-widgets-controller.php'
WIDGET_TYPES_CTRL_SRC = 'wp-includes/rest-api/endpoints/class-wp-rest-widget-types-controller.php'

PROGRAMS = {
    # Suite 1: WP_REST_Widgets_Controller (all 20 methods + class + 4 hooks).
    'WP_REST_Widgets_Controller::create_item': [
        {
            'sidebars': [
                {
                    'id': 'sidebar-1',
                    'name': 'Primary Sidebar',
                    'description': 'Private primary sidebar.',
                    'class': 'primary-cls',
                    'before_widget': '<li id="%1$s" class="widget %2$s">',
                    'after_widget': '</li>',
                    'before_title': '<h2 class="widgettitle">',
                    'after_title': '</h2>',
                    'show_in_rest': False,
                },
                {
                    'id': 'sidebar-pub',
                    'name': 'Public Sidebar',
                    'description': 'Public sidebar.',
                    'class': 'pub-cls',
                    'before_widget': '<div id="%1$s" class="widget %2$s">',
                    'after_widget': '</div>',
                    'before_title': '<h3>',
                    'after_title': '</h3>',
                    'show_in_rest': True,
                },
            ],
            'note_instances': {
                '2': {'title': 'Hello Note', 'body': 'Alpha & <body/>'},
                '3': {},
            },
            'legacy_instances': {
                '2': {'label': 'Legacy Alpha'},
            },
            'sidebars_widgets': {
                'wp_inactive_widgets': ['wprs_note-3'],
                'sidebar-1': ['wprs_note-2', 'wprs_legacy-2', 'ghost-99'],
                'sidebar-pub': ['wprs_single'],
                'array_version': 3,
            },
            'additional_fields': {
                'widget': {
                    'wprs_w_extra': {
                        'get_callback': 'wprs_rw_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra widget field.',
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
                ['get_public_item_schema', True],
                ['get_collection_params'],
                ['sanitize_form_data', 'widget-wprs_note[2][title]=Hello+World&widget-wprs_note[2][body]=Line+1'],
                ['retrieve_widgets_once'],
                # check_read_sidebar_permission
                ['check_read_sidebar_permission', 'sidebar-pub'],
                ['check_read_sidebar_permission', 'sidebar-1'],
                ['check_read_sidebar_permission', 'wp_inactive_widgets'],
                ['check_read_sidebar_permission', 'missing-sb'],
                # Permissions across anonymous (0), subscriber (6), admin (1)
                ['set_user', 0],
                ['permissions_check'],
                ['create_item_permissions_check'],
                ['update_item_permissions_check'],
                ['delete_item_permissions_check'],
                ['get_item_permissions_check', 'wprs_single'],
                ['get_item_permissions_check', 'wprs_note-2'],
                ['get_item_permissions_check', 'missing-9'],
                ['get_items_permissions_check', True, None],
                ['get_items_permissions_check', True, 'sidebar-pub'],
                ['get_items_permissions_check', False, 'sidebar-1'],
                ['get_items_permissions_check', False, None],
                ['set_user', 6],
                ['permissions_check'],
                ['create_item_permissions_check'],
                ['update_item_permissions_check'],
                ['delete_item_permissions_check'],
                ['get_item_permissions_check', 'wprs_note-2'],
                ['get_items_permissions_check', False, None],
                ['set_user', 1],
                ['permissions_check'],
                ['create_item_permissions_check'],
                ['update_item_permissions_check'],
                ['delete_item_permissions_check'],
                ['get_item_permissions_check', 'wprs_note-2'],
                ['get_item_permissions_check', 'missing-9'],
                ['get_items_permissions_check', False, None],
                # Reads: HEAD, anonymous public-only, admin all, sidebar filter, contexts, _fields
                ['get_items', 'HEAD', {}],
                ['set_user', 0],
                ['get_items', 'GET', {}],
                ['set_user', 1],
                ['get_items', 'GET', {}],
                ['get_items', 'GET', {'sidebar': 'sidebar-1'}],
                ['get_items', 'GET', {'sidebar': 'sidebar-1', 'context': 'edit'}],
                ['get_items', 'GET', {'sidebar': 'sidebar-pub', '_fields': 'id,sidebar'}],
                # get_item: view, embed, edit, inactive, legacy (no raw), empty instance (stdClass), missing, unregistered
                ['get_item', 'GET', 'wprs_note-2', {'context': 'view'}],
                ['get_item', 'GET', 'wprs_note-2', {'context': 'embed'}],
                ['get_item', 'GET', 'wprs_note-2', {'context': 'edit'}],
                ['get_item', 'GET', 'wprs_note-3', {'context': 'edit'}],
                ['get_item', 'GET', 'wprs_legacy-2', {'context': 'edit'}],
                ['get_item', 'GET', 'wprs_single', {'context': 'edit'}],
                ['get_item', 'GET', 'wprs_note-2', {'context': 'view', 'add_extra': True}],
                ['get_item', 'GET', 'wprs_note-2', {'context': 'edit', '_fields': 'id,sidebar,_links'}],
                ['get_item', 'GET', 'missing-9', {}],
                ['get_item', 'GET', 'ghost-99', {}],
                # prepare_links + rest_prepare_widget filter (GET & HEAD)
                ['prepare_links', {'id': 'wprs_note-2', 'id_base': 'wprs_note', 'sidebar': 'sidebar-1'}],
                ['prepare_links', {'id': 'wprs_single', 'id_base': '', 'sidebar': 'sidebar-pub'}],
                ['prepare_item_with_filter', 'GET', 'wprs_note-2', 'sidebar-1'],
                ['prepare_item_with_filter', 'HEAD', 'wprs_note-2', 'sidebar-1'],
                # save_widget error branches (via create_item)
                ['create_item', {'sidebar': 'sidebar-1'}],
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'wprs_readonly'}],
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'nonexistent_type'}],
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'wprs_single', 'instance': {'raw': {'x': '1'}}}],
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'wprs_legacy', 'instance': {'raw': {'label': 'Nope'}}}],
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'wprs_note', 'instance': {'encoded': 'YTowOnt9', 'hash': 'badhash'}}],
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'wprs_note', 'instance': {'only_encoded': 'x'}}],
                # create_item success: raw (with quotes/slashes), signed encoded+hash, form_data, non-WP_Widget
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'wprs_note', 'instance': {'raw': {'title': "O'Reilly \"Note\" \\ 1", 'body': 'Created raw'}}}],
                ['create_item_signed', 'sidebar-1', 'wprs_legacy', {'label': 'Created signed'}],
                ['create_item', {'sidebar': 'sidebar-pub', 'id_base': 'wprs_note', 'form_data': {'widget-wprs_note': {'5': {'title': 'Via Form', 'body': 'Body 5'}}}}],
                ['create_item', {'sidebar': 'sidebar-1', 'id_base': 'wprs_single', 'form_data': {'single_text': 'Updated single'}}],
                # update_item: missing WP_Widget (404), update instance + move sidebar, move sidebar only, non-WP_Widget without sidebar
                ['update_item', 'wprs_note-999', {'sidebar': 'sidebar-1'}],
                ['update_item', 'wprs_note-2', {'sidebar': 'sidebar-pub', 'instance': {'raw': {'title': 'Edited Title', 'body': 'Edited Body'}}}],
                ['update_item', 'wprs_note-2', {'sidebar': 'sidebar-1'}],
                ['update_item_orphan_single', 'wprs_single', {'form_data': {'single_text': 'Orphan saved'}}],
                # delete_item: missing (404), soft delete (force=false), force delete (force=true)
                ['delete_item', 'missing-9', False],
                ['delete_item', 'wprs_note-2', False],
                ['delete_item', 'wprs_legacy-2', True],
            ],
        },
    ],
    # Suite 2: WP_REST_Widget_Types_Controller (all 16 unported methods + class + 4 hooks).
    'WP_REST_Widget_Types_Controller::encode_form_data': [
        {
            'additional_fields': {
                'widget-type': {
                    'wprs_wt_extra': {
                        'get_callback': 'wprs_rw_extra_get',
                        'update_callback': None,
                        'schema': {
                            'description': 'Extra widget type field.',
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
                ['get_public_item_schema', True],
                ['get_collection_params'],
                # Permissions across anonymous (0), subscriber (6), admin (1)
                ['set_user', 0],
                ['check_read_permission'],
                ['get_items_permissions_check'],
                ['get_item_permissions_check', 'wprs_note'],
                ['set_user', 6],
                ['check_read_permission'],
                ['get_items_permissions_check'],
                ['get_item_permissions_check', 'wprs_note'],
                ['set_user', 1],
                ['check_read_permission'],
                ['get_items_permissions_check'],
                ['get_item_permissions_check', 'wprs_note'],
                ['get_item_permissions_check', 'wprs_single'],
                ['get_item_permissions_check', 'unknown_type'],
                # get_widgets & get_widget (dedupe, html_entity_decode, classname array/object, ksort)
                ['get_widgets'],
                ['get_widget', 'wprs_note'],
                ['get_widget', 'wprs_single'],
                ['get_widget', 'wprs_objcls'],
                ['get_widget', 'unknown_type'],
                # get_items & get_item
                ['get_items', 'HEAD', {}],
                ['get_items', 'GET', {}],
                ['get_items', 'GET', {'_fields': 'id,name,is_multi'}],
                ['get_item', 'GET', 'wprs_note', {}],
                ['get_item', 'GET', 'wprs_single', {'context': 'embed'}],
                ['get_item', 'GET', 'wprs_note', {'add_extra': True}],
                ['get_item', 'GET', 'wprs_note', {'_fields': 'id,classname,_links'}],
                ['get_item', 'GET', 'unknown_type', {}],
                # prepare_links & prepare_item_for_response with defaults & rest_prepare_widget_type
                ['prepare_links', {'id': 'wprs_note'}],
                ['prepare_item_defaults', {'id': 'wprs_minimal', 'is_multi': False}],
                ['prepare_item_with_filter', 'GET', 'wprs_note'],
                ['prepare_item_with_filter', 'HEAD', 'wprs_note'],
                # get_widget_preview & get_widget_form (+ widget_form_callback & in_widget_form)
                ['get_widget_preview', 'wprs_note', {}],
                ['get_widget_preview', 'wprs_note', {'title': 'Preview Title', 'body': 'Preview Body'}],
                ['get_widget_form', 'wprs_note', 4, {'title': 'Form Title', 'body': 'Form Body'}, 'none'],
                ['get_widget_form', 'wprs_note', 4, {'title': 'Orig', 'body': 'B'}, 'hooks'],
                ['get_widget_form', 'wprs_note', 4, {'title': 'Suppressed', 'body': 'B'}, 'false'],
                # encode_form_data (+ widget_update_callback, widget_form_callback, in_widget_form)
                ['encode_form_data', 'wprs_single', {}, False],
                ['encode_form_data', 'wprs_note', {}, False],
                ['encode_form_data', 'wprs_note', {'number': 7}, False],
                ['encode_form_data', 'wprs_note', {'number': 'not_num'}, False],
                ['encode_form_data', 'wprs_note', {'instance': {'encoded': 'YTowOnt9', 'hash': 'badhash'}}, False],
                ['encode_form_data_signed', 'wprs_note', 5, {'title': 'Signed Prev', 'body': 'Kept'}, None, False],
                ['encode_form_data_signed', 'wprs_note', 5, {'title': 'Old', 'body': 'OldBody'}, {'widget-wprs_note': {'5': {'title': '  New <b>Title</b>  ', 'body': 'New Body'}}}, False],
                ['encode_form_data_signed', 'wprs_note', 5, {'title': 'Old', 'body': 'OldBody'}, {'widget-wprs_note': {'5': {'title': 'Filtered', 'body': 'B'}}}, True],
                ['encode_form_data_signed', 'wprs_legacy', 3, {'label': 'Prev'}, {'widget-wprs_legacy': {'3': {'label': 'Updated Legacy'}}}, False],
            ],
        },
    ],
}

GOLDENS = {
    'WP_REST_Widgets_Controller::create_item': (
        WIDGETS_CTRL_SRC,
        len(PROGRAMS['WP_REST_Widgets_Controller::create_item']),
    ),
    'WP_REST_Widget_Types_Controller::encode_form_data': (
        WIDGET_TYPES_CTRL_SRC,
        len(PROGRAMS['WP_REST_Widget_Types_Controller::encode_form_data']),
    ),
}


def programs_for(function):
    return PROGRAMS[function]
