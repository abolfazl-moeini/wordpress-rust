"""Inputs for wp-includes/comment.php and comment-template.php helpers; results come from pinned PHP."""
import random

COMMENT = 'wp-includes/comment.php'
TEMPLATE = 'wp-includes/comment-template.php'
COUNTS = {
    'get_comment_statuses': 4,
    'get_default_comment_status': 96,
    'separate_comments': 64,
    'wp_get_comment_fields_max_lengths': 16,
    'wp_check_comment_data_max_lengths': 96,
    'wp_check_comment_disallowed_list': 160,
    'privacy_ping_filter': 32,
    'wp_should_disable_pings_for_environment': 12,
    'wp_maybe_disable_xmlrpc_pingback_for_environment': 24,
    'wp_cache_set_comments_last_changed': 8,
    'wp_lazyload_comment_meta': 16,
    'wp_throttle_comment_flood': 96,
    'wp_transition_comment_status': 128,
    '_clear_modified_cache_on_transition_comment_status': 48,
    '_close_comments_for_old_post': 128,
    '_close_comments_for_old_posts': 96,
    'get_comment_pages_count': 160,
    'wp_maybe_disable_outgoing_pings_for_environment': 12,
    'wp_defer_comment_counting': 64,
    'wp_check_comment_flood': 160,
    'wp_update_comment_count': 96,
}
REST = 'wp-includes/rest-api.php'
REST_COUNTS = {
    'rest_is_array': 96, 'rest_is_object': 64, 'rest_is_ip_address': 160, 'rest_parse_hex_color': 96,
    'rest_are_values_equal': 160, 'rest_stabilize_value': 96, 'rest_get_best_type_for_value': 128,
    'rest_sanitize_array': 96, 'rest_sanitize_object': 64, 'rest_validate_array_contains_unique_items': 96,
    'rest_get_allowed_schema_keywords': 2, 'rest_default_additional_properties_to_false': 96,
    'rest_validate_json_schema_pattern': 128, 'rest_find_matching_pattern_property_schema': 64,
    'rest_get_url_prefix': 8, 'rest_validate_null_value_from_schema': 32,
    'rest_validate_boolean_value_from_schema': 48,
}
REST_COUNTS.update({
    'rest_is_field_included': 64, 'rest_get_avatar_sizes': 8, 'rest_get_endpoint_args_for_schema': 96,
    'rest_convert_error_to_response': 96, 'rest_ensure_request': 16,
    'rest_validate_value_from_schema': 400, 'rest_sanitize_value_from_schema': 320, 'rest_validate_enum': 96,
    'rest_validate_string_value_from_schema': 96, 'rest_validate_integer_value_from_schema': 96,
    'rest_validate_number_value_from_schema': 128, 'rest_validate_array_value_from_schema': 128,
    'rest_validate_object_value_from_schema': 128, 'rest_handle_multi_type_schema': 64,
    'rest_find_any_matching_schema': 96, 'rest_find_one_matching_schema': 96,
})
REQ = 'wp-includes/rest-api/class-wp-rest-request.php'
REQ_METHODS = ['__construct', 'add_header', 'canonicalize_header_name', 'get_attributes', 'get_body', 'get_body_params',
               'get_content_type', 'get_default_params', 'get_file_params', 'get_header', 'get_header_as_array',
               'get_headers', 'get_json_params', 'get_method', 'get_param', 'get_parameter_order', 'get_params',
               'get_query_params', 'get_route', 'get_url_params', 'has_param', 'has_valid_params',
               'is_json_content_type', 'is_method', 'offsetExists', 'offsetGet', 'offsetSet', 'offsetUnset',
               'parse_body_params', 'parse_json_params', 'remove_header', 'sanitize_params', 'set_attributes',
               'set_body', 'set_body_params', 'set_default_params', 'set_file_params', 'set_header', 'set_headers',
               'set_method', 'set_param', 'set_query_params', 'set_route', 'set_url_params']
REQ_FUNCS = {'WP_REST_Request::' + m: 40 for m in REQ_METHODS}
WIDGETS = 'wp-includes/widgets.php'
WIDGET_METHODS = ['register_sidebar', 'register_sidebars', 'unregister_sidebar', 'is_registered_sidebar',
                  'wp_get_widget_defaults', '_get_widget_id_base', 'wp_parse_widget_id', 'wp_widget_description']
REST_COUNTS.update(REQ_FUNCS)
COUNTS.update(REST_COUNTS)
WIDGET2_METHODS = ['wp_register_sidebar_widget', 'wp_unregister_sidebar_widget', 'wp_register_widget_control',
                   'wp_unregister_widget_control', '_register_widget_update_callback', '_register_widget_form_callback',
                   'wp_get_sidebars_widgets', 'wp_set_sidebars_widgets', 'wp_assign_widget_to_sidebar',
                   'is_dynamic_sidebar', 'is_active_sidebar', 'is_active_widget']
COUNTS.update({name: 48 for name in WIDGET_METHODS})
WIDGET3_METHODS = ['_wp_remove_unregistered_widgets', 'wp_get_sidebar', 'wp_map_sidebars_widgets', 'wp_use_widgets_block_editor']
COUNTS.update({name: 48 for name in WIDGET2_METHODS})
FILTER_CTX = ['rest_filter_response_by_context']
ROUTE_METHODS_EXTRA = ['register_rest_field']
WIDGET4_METHODS = ['wp_convert_widget_settings', 'wp_widget_rss_process', 'wp_widget_rss_form']
WIDGET5_METHODS = ['wp_sidebar_description']
HTTP_RESP = ['__construct', 'get_data', 'get_headers', 'get_status', 'header', 'jsonSerialize', 'set_data', 'set_headers', 'set_status']
REST_RESP = ['add_link', 'add_links', 'as_error', 'get_curies', 'get_links', 'get_matched_handler', 'get_matched_route', 'is_error', 'link_header', 'remove_link', 'set_matched_handler', 'set_matched_route']
RESP_FUNCS = ['WP_HTTP_Response::' + m for m in HTTP_RESP] + ['WP_REST_Response::' + m for m in REST_RESP]
AUTH_METHODS = ['rest_cookie_collect_status', 'rest_application_password_collect_status',
                'rest_application_password_check_errors', 'rest_get_authenticated_app_password']
ROUTE_METHODS = ['rest_get_route_for_post_type_items', 'rest_get_route_for_taxonomy_items', 'rest_get_route_for_post',
                 'rest_get_route_for_term']
COUNTS.update({name: 64 for name in ROUTE_METHODS})
COUNTS.update({name: 96 for name in WIDGET4_METHODS})
COUNTS.update({'register_rest_field': 64})
COUNTS.update({name: 64 for name in WIDGET5_METHODS})
COUNTS.update({name: 64 for name in AUTH_METHODS})
COUNTS.update({name: 40 for name in RESP_FUNCS})
COUNTS.update({'rest_filter_response_by_context': 160})
COUNTS.update({name: 96 for name in WIDGET3_METHODS})
SOURCES = {name: (REQ if name.startswith('WP_REST_Request::') else REST) for name in REST_COUNTS}
SOURCES.update({name: WIDGETS for name in WIDGET_METHODS + WIDGET2_METHODS + WIDGET3_METHODS + WIDGET4_METHODS + WIDGET5_METHODS})
SOURCES.update({name: REST for name in ROUTE_METHODS + FILTER_CTX + ROUTE_METHODS_EXTRA + AUTH_METHODS})
SOURCES.update({name: ('wp-includes/class-wp-http-response.php' if name.startswith('WP_HTTP') else 'wp-includes/rest-api/class-wp-rest-response.php') for name in RESP_FUNCS})
SERVER = 'wp-includes/rest-api/class-wp-rest-server.php'
SERVER_METHODS = ['__construct', 'register_route', 'get_routes', 'get_namespaces', 'get_route_options', 'is_dispatching',
                  'get_json_encode_options']
SERVER_FUNCS = ['WP_REST_Server::' + m for m in SERVER_METHODS]
COUNTS.update({name: 48 for name in SERVER_FUNCS})
SOURCES.update({name: SERVER for name in SERVER_FUNCS})
SERVER2_METHODS = ['get_headers', 'get_data_for_route', 'get_data_for_routes']
SERVER2_FUNCS = ['WP_REST_Server::' + m for m in SERVER2_METHODS]
COUNTS.update({name: 64 for name in SERVER2_FUNCS})
SOURCES.update({name: SERVER for name in SERVER2_FUNCS})
WPC = 'wp-includes/class-wp-comment.php'
WPC_METHODS = ['__construct', 'to_array', 'add_child', 'get_child', 'get_children', 'populated_children']
WPC_FUNCS = ['WP_Comment::' + m for m in WPC_METHODS]
COUNTS.update({name: 64 for name in WPC_FUNCS})
SOURCES.update({name: WPC for name in WPC_FUNCS})
WIDGET_CLASS = 'wp-includes/class-wp-widget.php'
WIDGET_CLASS_METHODS = ['__construct', 'get_field_name', 'get_field_id', '_register', '_set', '_get_display_callback',
                        '_get_update_callback', '_get_form_callback', 'is_preview', 'display_callback', 'update_callback',
                        'form_callback', '_register_one', 'save_settings', 'get_settings', 'update', 'form']
WIDGET_CLASS_FUNCS = ['WP_Widget::' + m for m in WIDGET_CLASS_METHODS]
COUNTS.update({name: 48 for name in WIDGET_CLASS_FUNCS})
SOURCES.update({name: WIDGET_CLASS for name in WIDGET_CLASS_FUNCS})
WFACTORY = 'wp-includes/class-wp-widget-factory.php'
WFACTORY_METHODS = ['__construct', 'register', 'unregister', '_register_widgets', 'get_widget_object', 'get_widget_key']
WFACTORY_FUNCS = ['WP_Widget_Factory::' + m for m in WFACTORY_METHODS]
COUNTS.update({name: 48 for name in WFACTORY_FUNCS})
SOURCES.update({name: WFACTORY for name in WFACTORY_FUNCS})
WRUNTIME_FUNCS = ['register_widget', 'unregister_widget', 'the_widget', 'dynamic_sidebar']
COUNTS.update({name: 64 for name in WRUNTIME_FUNCS})
SOURCES.update({name: WIDGETS for name in WRUNTIME_FUNCS})
RROUTE_FUNCS = ['register_rest_route', 'rest_handle_options_request', 'wp_is_rest_endpoint', 'WP_REST_Server::check_authentication']
COUNTS.update({name: 64 for name in RROUTE_FUNCS})
SOURCES.update({name: (SERVER if name.startswith('WP_REST_Server') else REST) for name in RROUTE_FUNCS})
WCQ_FUNCS = ['WP_Comment_Query::' + m for m in ['__construct', 'parse_query', 'parse_order', '__call']]
COUNTS.update({name: 48 for name in WCQ_FUNCS})
SOURCES.update({name: 'wp-includes/class-wp-comment-query.php' for name in WCQ_FUNCS})
CORE_WIDGET_FILES = {'WP_Nav_Menu_Widget': 'class-wp-nav-menu-widget.php', 'WP_Widget_Archives': 'class-wp-widget-archives.php',
                     'WP_Widget_Block': 'class-wp-widget-block.php', 'WP_Widget_Calendar': 'class-wp-widget-calendar.php',
                     'WP_Widget_Categories': 'class-wp-widget-categories.php', 'WP_Widget_Custom_HTML': 'class-wp-widget-custom-html.php',
                     'WP_Widget_Links': 'class-wp-widget-links.php', 'WP_Widget_Meta': 'class-wp-widget-meta.php',
                     'WP_Widget_Pages': 'class-wp-widget-pages.php', 'WP_Widget_Recent_Comments': 'class-wp-widget-recent-comments.php',
                     'WP_Widget_Recent_Posts': 'class-wp-widget-recent-posts.php', 'WP_Widget_RSS': 'class-wp-widget-rss.php',
                     'WP_Widget_Search': 'class-wp-widget-search.php', 'WP_Widget_Tag_Cloud': 'class-wp-widget-tag-cloud.php',
                     'WP_Widget_Text': 'class-wp-widget-text.php'}
CORE_WIDGET_FUNCS = [c + '::__construct' for c in CORE_WIDGET_FILES]
COUNTS.update({name: 6 for name in CORE_WIDGET_FUNCS})
SOURCES.update({c + '::__construct': 'wp-includes/widgets/' + f for c, f in CORE_WIDGET_FILES.items()})
CW_METHODS = ['get_setting_id', 'parse_widget_id', 'parse_widget_setting_id', 'get_setting_type', 'is_wide_widget',
              'sanitize_sidebar_widgets', 'sanitize_sidebar_widgets_js_instance', 'tally_rendered_widgets', 'is_widget_rendered',
              'is_sidebar_rendered', 'tally_sidebars_via_is_active_sidebar_calls', 'tally_sidebars_via_dynamic_sidebar_calls',
              'get_selective_refreshable_widgets', 'is_widget_selective_refreshable', 'get_setting_args', 'start_dynamic_sidebar',
              'end_dynamic_sidebar', 'filter_dynamic_sidebar_params', 'filter_wp_kses_allowed_data_attributes',
              'filter_sidebars_widgets_for_rendering_widget', 'is_option_capture_ignored', 'get_captured_options',
              'get_captured_option', 'count_captured_options', 'start_capturing_option_updates', 'stop_capturing_option_updates',
              'capture_filter_pre_update_option', 'capture_filter_pre_get_option']
CW_FUNCS = ['WP_Customize_Widgets::' + m for m in CW_METHODS]
COUNTS.update({name: 40 for name in CW_FUNCS})
SOURCES.update({name: 'wp-includes/class-wp-customize-widgets.php' for name in CW_FUNCS})
CM_METHODS = ['_sanitize_header_textcolor', '_sanitize_background_setting', '_validate_external_header_video',
              '_sanitize_external_header_video', '_cmp_priority', 'customize_preview_html5', 'customize_preview_base',
              'customize_preview_signature', 'remove_preview_signature', 'wp_redirect_status', 'set_autofocus',
              'settings_previewed', 'doing_ajax']
CM_FUNCS = ['WP_Customize_Manager::' + m for m in CM_METHODS]
COUNTS.update({name: 32 for name in CM_FUNCS})
SOURCES.update({name: 'wp-includes/class-wp-customize-manager.php' for name in CM_FUNCS})
RSSW_FUNCS = ['WP_Widget_RSS::form', 'WP_Widget_RSS::update']
COUNTS.update({name: 48 for name in RSSW_FUNCS})
SOURCES.update({name: 'wp-includes/widgets/class-wp-widget-rss.php' for name in RSSW_FUNCS})
WIDGET_CLASS_FUNCS.append('WP_Widget::WP_Widget')
WFACTORY_FUNCS.append('WP_Widget_Factory::WP_Widget_Factory')
COUNTS.update({'WP_Widget_Factory::WP_Widget_Factory': 12, 'WP_Widget::WP_Widget': 24, 'wp_strip_inline_note_markers': 96, 'wp_check_widget_editor_deps': 16, 'WP_REST_Request::from_url': 96, 'check_comment_flood_db': 12, 'wp_create_initial_comment_meta': 2})
SOURCES.update({'WP_Widget_Factory::WP_Widget_Factory': WFACTORY, 'WP_Widget::WP_Widget': WIDGET_CLASS, 'WP_REST_Request::from_url': REQ, 'wp_check_widget_editor_deps': WIDGETS})
FUNCTIONS = {name: (SOURCES.get(name, COMMENT), count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode()).hex()}


def arr(pairs):
    """A PHP array in the transport form: [[key, value], ...]; str keys and values become hex."""
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def filter_spec(rng, rets):
    """No filter, a pass-through filter, or one returning a fixed value."""
    pick = rng.random()
    if pick < .4:
        return None
    if pick < .55:
        return {'pass': True}
    return {'ret': rng.choice(rets)}


POST_TYPES = ['post', 'page', 'attachment', 'wp_block', 'nav_menu_item', 'revision', 'wp_template',
              'custom_unknown', '', 'Post', 'PAGE', 'wp_navigation', 'customize_changeset']
COMMENT_TYPES = ['comment', 'pingback', 'trackback', '', 'note', 'Pingback', 'review', 'comment ', 'pings']
STATUS_OPTIONS = [hx('open'), hx('closed'), hx(''), hx('0'), 0, 1, None, hx('weird'), True]
TYPE_POOL = ['comment', 'trackback', 'pingback', '', None, 'pings', 'review', 'note', '0', '5', 'Comment',
             '00', 'comment ', 'é', '5', 'trackback']
KEYS = ['viagra', 'Cheap Pills', 'a.b', 'x#y', '(x)', 'ünï', 'ÄÖ', '0', ' ', '', 'spam\n\nfoo', '  trim  ',
        '1.2.3', 'CASEfold', 'İ', 'K', 'ß', '[abc]', 'a|b', 'x*', '\\d', 'bad\n0\nviagra', '^start', 'end$',
        b'\xff\xfe', '😀', '10.0.0.', 'curl/', 'http://spam', 'a\r\nb', '\tviagra\t', '%']
SUBJECTS = ['', 'Alice', 'alice@example.com', 'http://example.com/spam', 'Buy VIAGRA now', 'cheap pills',
            '<b>vi</b>agra', 'v<i>i</i>agra', 'a.b', 'axb', 'x#y', 'X#Y', '(x)', 'x', 'ÜNÏ', 'ünï', 'äö', 'ÄÖ',
            '0', 'casefold', 'CaseFold', 'ß', 'ẞ', 'SS', 'i̇', 'i', 'İ', 'k', 'K', '[abc]', 'b', '1.2.3',
            '1x2x3', '10.0.0.5', '192.168.1.1', 'Mozilla/5.0 (curl/8.0)', 'spam\nfoo', 'start here', 'the end',
            b'\xff', b'bad\xc3(', '😀 smile', '<p>cheap</p> <em>pills</em>', '<script>viagra</script>', 'a|b', 'a',
            '50% off', '\\d', '5']
SITES = [hx(''), hx('http://a.example/ping'), hx('http://a.example\nhttp://b.example'), arr([(0, 'http://x')]), 0, None, True]
BLOG_PUBLIC = [hx('0'), hx('1'), hx(''), hx('2'), hx('00'), hx(' 0'), 0, 1, None, True, hx('-1')]


def string_of(rng, length):
    """A string of exactly `length` bytes mixing ASCII and two-byte characters."""
    wide = rng.randint(0, length // 2) if rng.random() < .5 else 0
    return ('é' * wide + 'a' * (length - 2 * wide)).encode()


def val(x):
    return hx(x) if isinstance(x, (str, bytes)) else x


STATUS_POOL = ['hold', 'approve', 'approved', 'unapproved', 'spam', 'trash', 'post-trashed', 0, 1, '0', '1', '', 'x y',
               2, True, False, None, 'Approved', 'HOLD', ' 1']
OLD_DATES = ['2000-01-01 00:00:00', '1970-01-01 00:00:00', '2010-06-15 12:30:00', '2999-12-31 23:59:59',
             '0000-00-00 00:00:00', 'garbage', '', '2038-01-19 03:14:08', '1999-12-31 23:59:59']
CLOSE_POST_TYPES = ['post', 'page', 'attachment', 'custom', '', 'Post']
CLOSE_OPTIONS = ['1', '0', '', 1, 0, None, 'yes']
CLOSE_DAYS = ['0', '', '1', '30', 1, 365, 100000, 5000000, None, 'abc', '-5', -1]
TYPE_FILTERS = [None, {'pass': True}, {'ret': arr([(0, 'post'), (1, 'page')])}, {'ret': arr([])},
                {'ret': arr([(0, 'attachment')])}, {'ret': arr([(0, 'custom'), (1, 'post')])}]


RV_STRINGS = ['', '0', '1', 'true', 'false', 'TRUE', 'False', 'a,b', '1,2,3', ' 5 ', '5.5', 'abc', '#fff', 'é',
              '-3', '+7', '1e3', '0x1A', ' ', 'a b\tc', '2', 'null']
RV_KEYS = ['b', 'a', 'B', '10', '9', 'x1', '1.5', 'z', '', 'é', '0', '_', 'a1', 'a10', 'a9']


def rv(rng, depth=0):
    pick = rng.random()
    if pick < .08:
        return None
    if pick < .18:
        return rng.choice([True, False])
    if pick < .36:
        return rng.choice([0, 1, -1, 2, 42, 1000000, 7])
    if pick < .46:
        return rng.choice([0.0, 1.5, -2.25, 3.0, 1000.0, 0.1])
    if pick < .78 or depth >= 2:
        return hx(rng.choice(RV_STRINGS))
    if rng.random() < .5:
        return {'array': [[i, rv(rng, depth + 1)] for i in range(rng.choice([0, 1, 2, 3]))]}
    keys = rng.sample(RV_KEYS + [0, 1, 2, 5, 10], rng.choice([1, 2, 3, 4]))
    return {'array': [[hx(k) if isinstance(k, str) else k, rv(rng, depth + 1)] for k in keys]}


IPS = ['127.0.0.1', '0.0.0.0', '255.255.255.255', '256.1.1.1', '1.2.3', '1.2.3.4.5', '01.2.3.4', '001.002.003.004',
       '1.2.3.4\n', ' 1.2.3.4', '1.2.3.04', '192.168.001.1', 'a.b.c.d', '', '::', '::1', '1::', '1::2', 'fe80::1',
       'FE80::ABCD', '2001:db8::ff00:42:8329', '2001:0db8:0000:0000:0000:ff00:0042:8329', '1:2:3:4:5:6:7:8',
       '1:2:3:4:5:6:7::', '::2:3:4:5:6:7:8', '1:2:3:4:5:6:7:8:9', '12345::1', 'g::1', '1::g', '::ffff:1.2.3.4',
       '::1.2.3.4', '1:2:3:4:5:6:1.2.3.4', '1:2:3:4:5::1.2.3.4', '::ffff:256.1.1.1', '1:2:3:4:5:6:1.2.3', ':1:2:3:4:5:6:7',
       '1:2:3:4:5:6:7:', '1::2::3', ':::', '1:::2', 'fe80::1%eth0', '[::1]', '0:0:0:0:0:0:0:1', '0000::0000', '1:2:3:4:5:6:7:0',
       '::ffff:01.2.3.4', '::1.2.3', '1.2.3.4::', '::1\n', 'localhost', '1,2,3,4', '1.2.3.-4', '+1.2.3.4', '1:2:3::4:5:6:7',
       '1:2::3:4:5:6:7', '1::2:3:4:5:6:7', '1:2:3:4::5:6:7', 'ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255', ':', '.', '::.']
HEX_COLORS = ['#fff', '#FFFFFF', '#abc', '#abcd', '#12345g', 'fff', '#fff\n', '#ffffff\n\n', '', '#', '#ffff', '#ggg',
              '# fff', '#ABCDEF', '#abcdef1', '#aBc', '##fff', '#fff ', ' #fff', '#00000', '#0000000']
PATTERNS = ['^a', 'a#b', '[a-z]+', '^\\d+$', '(?i)x', '^é', '(', '', '.*', '\\#', '^[a-z]+_\\d+$', 'a|b', '#', '^$', 'é+',
            '\\p{L}+', '[', 'x{2}', '\\bfoo\\b', '^(?:a|b)c$']
PATTERN_VALUES = ['a', 'ab', 'a#b', 'xyz', '123', 'X', 'é', 'éé', '', 'foo', 'a foo b', 'a_1', 'bc', 'ac', 'abc', 'xx', '#']
ALL_TYPES = ['array', 'object', 'integer', 'number', 'boolean', 'string', 'null', 'bogus']


def schema(rng, depth=0):
    pairs = []
    kind = rng.choice(['object', 'array', 'string', 'integer', ['object', 'null'], ['array', 'string'], 'object',
                       'array', None])
    if kind is not None:
        pairs.append(('type', hx(kind) if isinstance(kind, str) else {'array': [[i, hx(k)] for i, k in enumerate(kind)]}))
    names = kind if isinstance(kind, list) else [kind]
    if depth < 2:
        if 'object' in names and rng.random() < .8:
            pairs.append(('properties', {'array': [[hx(k), schema(rng, depth + 1)]
                                                    for k in rng.sample(['a', 'b', 'c'], rng.choice([1, 2]))]}))
        if 'object' in names and rng.random() < .4:
            pairs.append(('patternProperties', {'array': [[hx('^x'), schema(rng, depth + 1)]]}))
        if 'array' in names and rng.random() < .8:
            pairs.append(('items', schema(rng, depth + 1)))
    if 'object' in names and rng.random() < .3:
        pairs.append(('additionalProperties', rng.choice([True, False, None])))
    if rng.random() < .3:
        pairs.append(('description', hx('d')))
    return {'array': [[hx(k), v] for k, v in pairs]}


NUMS = [0, 1, -1, 5, 10, 11, 100, 2.5, 3.0, hx('7'), hx('2.5'), hx('abc'), hx(' 4 '), hx('1e2'), True, None]
STRS = ['', 'a', 'abc', 'abcdef', 'héllo', 'a@b.co', 'not an email', '#fff', '#ggg', '2020-01-01T00:00:00', 'nope',
        '127.0.0.1', '::1', '1.2.3', 'f47ac10b-58cc-4372-a716-446655440000', 'xyz', 'a b', '<b>x</b>', 'x\ty',
        'http://example.com', 'javascript:alert(1)', 'one', 'two', 'three', 'a#b', 'foo_1']
FORMATS = ['hex-color', 'date-time', 'email', 'ip', 'uuid', 'uri', 'text-field', 'textarea-field', 'bogus']
SIMPLE_TYPES = ['string', 'integer', 'number', 'boolean', 'null', 'array', 'object']


def vval(rng, kind, depth=0):
    if kind == 'string':
        return hx(rng.choice(STRS))
    if kind in ('integer', 'number'):
        return rng.choice(NUMS)
    if kind == 'boolean':
        return rng.choice([True, False, hx('true'), hx('false'), 0, 1, hx('0'), hx('1'), hx('yes'), 2, None])
    if kind == 'null':
        return rng.choice([None, None, 0, hx(''), False])
    if kind == 'array':
        n = rng.choice([0, 1, 2, 3, 4])
        items = [vval(rng, rng.choice(['string', 'integer', 'boolean'])) for _ in range(n)]
        if items and rng.random() < .3:
            items.append(items[0])
        if rng.random() < .15:
            return hx(rng.choice(['a,b', '1,2', '']))
        return {'array': [[i, v] for i, v in enumerate(items)]}
    if kind == 'object':
        if rng.random() < .1:
            return {'array': []}
        keys = rng.sample(['a', 'b', 'c', 'xk', 'zz', 'name'], rng.choice([0, 1, 2, 3]))
        return {'array': [[hx(k), vval(rng, rng.choice(['string', 'integer', 'boolean']))] for k in keys]}
    return rv(rng, depth)


def vschema(rng, depth=0, kind=None):
    kind = kind or rng.choice(SIMPLE_TYPES + ['string', 'integer', 'object', 'array'])
    pairs = []
    if rng.random() < .1:
        t = rng.sample(SIMPLE_TYPES + ['bogus'], rng.choice([2, 3]))
        pairs.append(('type', {'array': [[i, hx(x)] for i, x in enumerate(t)]}))
    elif rng.random() < .04:
        pass
    else:
        pairs.append(('type', hx(kind)))
    if kind in ('integer', 'number'):
        if rng.random() < .5:
            pairs.append(('minimum', rng.choice([0, 1, 5, 10, 2.5])))
        if rng.random() < .5:
            pairs.append(('maximum', rng.choice([10, 11, 100, 50, 7.5])))
        if rng.random() < .3:
            pairs.append(('exclusiveMinimum', rng.choice([True, False])))
        if rng.random() < .3:
            pairs.append(('exclusiveMaximum', rng.choice([True, False])))
        if rng.random() < .25:
            pairs.append(('multipleOf', rng.choice([1, 2, 5, 0.5, 0, hx('3')])))
    if kind == 'string':
        if rng.random() < .4:
            pairs.append(('minLength', rng.choice([0, 1, 2, 3, hx('2')])))
        if rng.random() < .4:
            pairs.append(('maxLength', rng.choice([1, 2, 3, 5, 10])))
        if rng.random() < .25:
            pairs.append(('pattern', hx(rng.choice(['^a', '[a-z]+', '^\\d+$', 'é', 'a#b', '^x']))))
        if rng.random() < .3:
            pairs.append(('format', hx(rng.choice(FORMATS))))
    if kind == 'array' and depth < 2:
        if rng.random() < .6:
            pairs.append(('items', vschema(rng, depth + 1)))
        if rng.random() < .3:
            pairs.append(('minItems', rng.choice([0, 1, 2, 3])))
        if rng.random() < .3:
            pairs.append(('maxItems', rng.choice([1, 2, 3])))
        if rng.random() < .3:
            pairs.append(('uniqueItems', rng.choice([True, False])))
    if kind == 'object' and depth < 2:
        names = rng.sample(['a', 'b', 'c', 'name'], rng.choice([1, 2, 3]))
        if rng.random() < .8:
            props = []
            for k in names:
                sub = vschema(rng, depth + 1)
                if rng.random() < .2:
                    sub['array'].append([hx('required'), True])
                props.append([hx(k), sub])
            pairs.append(('properties', {'array': props}))
        if rng.random() < .3:
            pairs.append(('required', {'array': [[i, hx(k)] for i, k in enumerate(rng.sample(['a', 'b', 'name'], rng.choice([1, 2])))]}))
        if rng.random() < .25:
            pairs.append(('patternProperties', {'array': [[hx('^x'), vschema(rng, depth + 1, 'string')]]}))
        if rng.random() < .35:
            pairs.append(('additionalProperties', rng.choice([True, False, vschema(rng, depth + 1, 'string')])))
        if rng.random() < .2:
            pairs.append(('minProperties', rng.choice([1, 2])))
        if rng.random() < .2:
            pairs.append(('maxProperties', rng.choice([1, 2])))
    if rng.random() < .15:
        pairs.append(('enum', {'array': [[i, v] for i, v in enumerate(
            [vval(rng, kind if kind in ('string', 'integer', 'number', 'boolean') else 'string') for _ in range(rng.choice([1, 2, 3]))])]}))
    if rng.random() < .1:
        pairs.append(('title', hx(rng.choice(['Alpha', 'Beta', 'Gamma']))))
    return {'array': [[hx(k), v] for k, v in pairs]}


def combo_schema(rng, keyword):
    subs = []
    for i in range(rng.choice([1, 2, 3])):
        sub = vschema(rng, 1, rng.choice(['string', 'integer', 'number', 'boolean', 'object', 'array']))
        if rng.random() < .5:
            sub['array'].append([hx('title'), hx(rng.choice(['Alpha', 'Beta', 'Gamma', 'Delta']))])
        subs.append(sub)
    pairs = [[hx(keyword), {'array': [[i, sub] for i, sub in enumerate(subs)]}]]
    if rng.random() < .2:
        pairs.append([hx('type'), hx(rng.choice(['string', 'integer', 'object']))])
    return {'array': pairs}


def pick_schema_value(rng):
    roll = rng.random()
    if roll < .12:
        schema = combo_schema(rng, rng.choice(['anyOf', 'oneOf']))
        kinds = ['string', 'integer', 'number', 'boolean', 'object', 'array']
        return schema, vval(rng, rng.choice(kinds))
    kind = rng.choice(SIMPLE_TYPES + ['string', 'integer', 'object', 'array', 'string'])
    schema = vschema(rng, 0, kind)
    if rng.random() < .85:
        value = vval(rng, kind)
    else:
        value = vval(rng, rng.choice(SIMPLE_TYPES))
    keys = [pair[0]['hex'] for pair in schema['array']]
    if b'format'.hex() in keys and b'type'.hex() not in keys and not (isinstance(value, dict) and 'hex' in value):
        value = hx('abc')
    return schema, value


HEADER_NAMES = ['Content-Type', 'content-type', 'X-Foo-Bar', 'x_foo_bar', 'Accept', 'ACCEPT', 'X-Empty']
HEADER_VALUES = ['application/json', 'application/json; charset=utf-8', 'application/x-www-form-urlencoded',
                 'text/plain', 'APPLICATION/JSON ;x=1', 'application/vnd.api+json', 'application/ld+json', '', ';charset',
                 'notamime', 'multipart/form-data; boundary=x', 'application/json+oembed', 'a', 'b', '0', 'Text/HTML ; A=b']
BODIES = ['{"a":1,"b":[1,2]}', 'a=1&b[]=2&c[x]=y', '', '0', 'not json', '{"a":', '[1,2,3]', 'null',
          '{"a":{"b":2},"c":"d"}', 'a=5&b=hello', '{"a":"7","b":"x"}', 'x=1&x=2', 'rest_route=/x&a=1']
PARAM_KEYS = ['a', 'b', 'c', 'x', 'rest_route', 0, '1']
REQ_ATTRIBUTES = [
    None,
    [('args', [('a', [('type', 'integer')]), ('b', [('type', 'string')])])],
    [('args', [('a', [('type', 'integer'), ('required', True)]), ('b', [('type', 'string'), ('minLength', 2)])])],
    [('args', [('a', [('validate_callback', '__return_false')]), ('c', [('sanitize_callback', 'absint')])])],
    [('args', [('a', [('sanitize_callback', '__return_true'), ('validate_callback', 'rest_validate_request_arg'), ('type', 'integer')]),
               ('b', [('required', True)])])],
    [('args', [('c', [('type', 'array'), ('items', [('type', 'integer')])]), ('x', [('type', 'boolean')])])],
    [('args', [('a', [('type', 'integer')])]), ('validate_callback', '__return_false')],
    [('args', [('b', [('type', 'string'), ('enum', ['hello', 'x'])])]), ('validate_callback', '__return_true')],
    [('callback', 'x')],
]


def nest(pairs):
    if pairs and not all(isinstance(p, tuple) for p in pairs):
        pairs = list(enumerate(pairs))
    return {'array': [[hx(k) if isinstance(k, str) else k,
                       nest(v) if isinstance(v, list) else (hx(v) if isinstance(v, str) else v)] for k, v in pairs]}


def req_values(rng):
    kind = rng.random()
    if kind < .4:
        return hx(rng.choice(['x', '1', 'abc', '5', '']))
    if kind < .6:
        return rng.choice([1, 5, 0, True, False, None])
    if kind < .8:
        return {'array': [[i, hx(rng.choice(['p', 'q', '3']))] for i in range(rng.choice([0, 1, 2]))]}
    return {'array': [[hx(rng.choice(['a', 'b'])), hx('v')]]}


def req_group(rng, name, n):
    k = rng.choice(PARAM_KEYS)
    key_ = hx(k) if isinstance(k, str) else k
    ops = {
        'add_header': ['add_header', hx(rng.choice(HEADER_NAMES)), rng.choice([hx(rng.choice(HEADER_VALUES)), {'array': [[0, hx('m')], [1, hx('n')]]}])],
        'set_header': ['set_header', hx(rng.choice(HEADER_NAMES)), rng.choice([hx(rng.choice(HEADER_VALUES)), {'array': [[0, hx('m')], [1, hx('n')]]}, 5])],
        'remove_header': ['remove_header', hx(rng.choice(HEADER_NAMES))],
        'set_headers': ['set_headers', {'array': [[hx(rng.choice(HEADER_NAMES)), hx(rng.choice(HEADER_VALUES))] for _ in range(rng.choice([0, 1, 2]))]}, rng.choice([True, False, 1, None])],
        'canonicalize_header_name': ['canonicalize_header_name', hx(rng.choice(HEADER_NAMES + ['A-B-C', 'a_b']))],
        'get_header': ['get_header', hx(rng.choice(HEADER_NAMES))],
        'get_header_as_array': ['get_header_as_array', hx(rng.choice(HEADER_NAMES))],
        'get_headers': ['get_headers'], 'get_content_type': ['get_content_type'], 'is_json_content_type': ['is_json_content_type'],
        'get_method': ['get_method'], 'set_method': ['set_method', hx(rng.choice(['get', 'POST', 'put', 'Patch', '', 'delete']))],
        'is_method': ['is_method', hx(rng.choice(['get', 'POST', 'put', 'GET', '']))],
        'get_route': ['get_route'], 'set_route': ['set_route', hx(rng.choice(['/wp/v2/posts', '', '/x']))],
        'get_attributes': ['get_attributes'], 'set_attributes': ['set_attributes', nest(rng.choice([a for a in REQ_ATTRIBUTES if a] ))],
        'get_body': ['get_body'], 'set_body': ['set_body', rng.choice([hx(rng.choice(BODIES)), None])],
        'get_json_params': ['get_json_params'], 'parse_json_params': ['parse_json_params'],
        'parse_body_params': ['parse_body_params'], 'get_parameter_order': ['get_parameter_order'],
        'get_param': ['get_param', key_], 'has_param': ['has_param', key_], 'set_param': ['set_param', key_, req_values(rng)],
        'offsetExists': ['offsetExists', key_], 'offsetGet': ['offsetGet', key_], 'offsetSet': ['offsetSet', key_, req_values(rng)],
        'offsetUnset': ['offsetUnset', key_], 'get_params': ['get_params'],
        'get_url_params': ['get_url_params'], 'get_query_params': ['get_query_params'], 'get_body_params': ['get_body_params'],
        'get_file_params': ['get_file_params'], 'get_default_params': ['get_default_params'],
        'set_url_params': ['set_url_params', {'array': [[hx(rng.choice(['a', 'b', 'x'])), req_values(rng)]]}],
        'set_query_params': ['set_query_params', {'array': [[hx(rng.choice(['a', 'b', 'rest_route'])), req_values(rng)] for _ in range(rng.choice([0, 1, 2]))]}],
        'set_body_params': ['set_body_params', {'array': [[hx(rng.choice(['a', 'c', 'x'])), req_values(rng)]]}],
        'set_file_params': ['set_file_params', {'array': [[hx('file'), {'array': [[hx('name'), hx('f.txt')]]}]]}],
        'set_default_params': ['set_default_params', {'array': [[hx(rng.choice(['a', 'b', 'x'])), req_values(rng)]]}],
        'sanitize_params': ['sanitize_params'], 'has_valid_params': ['has_valid_params'],
        '__construct': ['get_method'],
    }
    return ops[name]


def req_program(rng, method_name):
    focus = method_name.split('::')[1]
    setup = []
    if rng.random() < .8:
        setup.append(['set_header', hx('Content-Type'), hx(rng.choice(HEADER_VALUES))])
    if rng.random() < .6:
        setup.append(['set_body', hx(rng.choice(BODIES))])
    for name in ['set_query_params', 'set_url_params', 'set_default_params', 'set_body_params']:
        if rng.random() < .5:
            setup.append(req_group(rng, name, 0))
    ops = list(setup)
    pool = ['get_param', 'has_param', 'set_param', 'get_params', 'get_parameter_order', 'get_json_params', 'get_header',
            'get_content_type', 'offsetGet', 'offsetExists', 'get_body_params', 'sanitize_params', 'has_valid_params']
    for _ in range(rng.choice([2, 3, 4, 6])):
        ops.append(req_group(rng, focus if rng.random() < .5 else rng.choice(pool), 0))
    ops.append(req_group(rng, focus, 0))
    ops.append(['get_params'])
    attrs = rng.choice(REQ_ATTRIBUTES)
    return {'method': hx(rng.choice(['GET', 'post', 'PUT', 'PATCH', 'DELETE', 'OPTIONS', 'POST', 'get'])),
            'route': hx(rng.choice(['/wp/v2/posts', '/x/(?P<id>\\d+)', ''])),
            'attributes': nest(attrs) if attrs else {'array': []}, 'permalink': rng.random() < .5,
            'order_filter': filter_spec(rng, [{'array': [[0, hx('GET'), ][:2]]}] if False else [
                {'array': [[0, hx('GET')], [1, hx('URL')]]}, {'array': [[0, hx('POST')], [1, hx('GET')], [2, hx('defaults')]]},
                {'array': [[0, hx('defaults')], [1, hx('GET')]]}, {'array': [[0, hx('JSON')], [1, hx('POST')]]}]) if rng.random() < .2 else None,
            'ops': ops}


SIDEBAR_NAMES = ['Footer %d', 'Box %s', 'Plain', '%d%%', 'Col %1$d', '', 'Main']
SIDEBAR_IDS = ['footer', 'sidebar-1', 'sidebar-2', 'side', 'a-1', 'x', '', '0', 'sidebar-3']
WIDGET_IDS = ['text-2', 'calendar', 'my-widget-10', 'a-b-3', 'x-', '-5', 'rss-0007', 'a-1\n', 'n-99999999999999999999', '', 'text', 'a--2', 'ABC-4']


def sidebar_args(rng):
    if rng.random() < .15:
        return hx(rng.choice(['name=Foo&id=foo', 'id=q&description=hi', '', 'name=N']))
    pairs = []
    if rng.random() < .6:
        pairs.append(('name', hx(rng.choice(SIDEBAR_NAMES))))
    if rng.random() < .6:
        pairs.append(('id', hx(rng.choice(SIDEBAR_IDS))))
    if rng.random() < .3:
        pairs.append(('description', hx(rng.choice(['A <b>desc</b>', 'plain', '']))))
    if rng.random() < .2:
        pairs.append(('class', hx('c')))
    if rng.random() < .2:
        pairs.append(('before_widget', hx('<div>')))
    if rng.random() < .15:
        pairs.append(('show_in_rest', True))
    return {'array': [[hx(k), v] for k, v in pairs]}


def widget_program(rng, function):
    ops = []
    for _ in range(rng.choice([1, 2, 3, 4])):
        r = rng.random()
        if r < .4:
            ops.append(['register_sidebar', sidebar_args(rng)])
        elif r < .65:
            ops.append(['register_sidebars', rng.choice([1, 2, 3, 0, -1, hx('2')]), sidebar_args(rng)])
        elif r < .8:
            ops.append(['unregister_sidebar', hx(rng.choice(SIDEBAR_IDS))])
        else:
            ops.append(['set_widget', hx(rng.choice(WIDGET_IDS[:6])), hx(rng.choice(['A <b>x</b>', 'plain & co', '']))])
    focus = {'register_sidebar': lambda: ['register_sidebar', sidebar_args(rng)],
             'register_sidebars': lambda: ['register_sidebars', rng.choice([1, 2, 3]), sidebar_args(rng)],
             'unregister_sidebar': lambda: ['unregister_sidebar', hx(rng.choice(SIDEBAR_IDS))],
             'is_registered_sidebar': lambda: ['is_registered_sidebar', rng.choice([hx(x) for x in SIDEBAR_IDS] + [1, None])],
             'wp_get_widget_defaults': lambda: ['wp_get_widget_defaults'],
             '_get_widget_id_base': lambda: ['_get_widget_id_base', hx(rng.choice(WIDGET_IDS))],
             'wp_parse_widget_id': lambda: ['wp_parse_widget_id', hx(rng.choice(WIDGET_IDS))],
             'wp_widget_description': lambda: ['wp_widget_description', rng.choice([hx(x) for x in WIDGET_IDS[:6]] + [1, None, {'array': []}])]}
    for _ in range(rng.choice([1, 2, 3])):
        ops.append(focus[function]())
    ops.append(['is_registered_sidebar', hx(rng.choice(SIDEBAR_IDS))])
    ops.append(['wp_get_widget_defaults'])
    return {'ops': ops, 'defaults_filter': filter_spec(rng, [arr([('name', 'Filtered'), ('class', 'f')]), arr([]), arr([('id', 'fx')])]) if rng.random() < .25 else None}


W2_IDS = ['text-2', 'Calendar-3', 'rss-4', 'x', 'a-1', 'TEXT-2', 'meta-5']
W2_CALLBACKS = ['wprs_wcb_a', 'wprs_wcb_b', 'wp_widget_text', 'nope', '', '0', None]
W2_OPTIONS = [None, [('classname', 'foo'), ('description', 'd <b>x</b>')], [('width', hx('300')), ('height', 5)], [('classname', 'c')], [('width', 'abc')]]


def sidebars_widgets_value(rng):
    pairs = []
    for name in rng.sample(['sidebar-1', 'footer', 'wp_inactive_widgets', 'orphaned_widgets_1', 'sidebar-2'], rng.choice([0, 1, 2, 3])):
        pairs.append((name, {'array': [[i, hx(w)] for i, w in enumerate(rng.sample(W2_IDS, rng.choice([0, 1, 2, 3])))]}))
    if rng.random() < .6:
        pairs.append(('array_version', 3))
    return {'array': [[hx(k), v] for k, v in pairs]}


def w2_op(rng, name):
    wid = hx(rng.choice(W2_IDS))
    opts = rng.choice(W2_OPTIONS)
    opts = {'array': [[hx(k), v if not isinstance(v, str) else hx(v)] for k, v in opts]} if opts else {'array': []}
    cb = rng.choice(W2_CALLBACKS)
    cbv = hx(cb) if isinstance(cb, str) else cb
    params = [{'array': [[hx('number'), rng.choice([1, 5])]]}] if rng.random() < .4 else []
    table = {
        'wp_register_sidebar_widget': ['wp_register_sidebar_widget', wid, hx(rng.choice(['Text', 'Cal'])), cbv, opts, *params],
        'wp_unregister_sidebar_widget': ['wp_unregister_sidebar_widget', wid],
        'wp_register_widget_control': ['wp_register_widget_control', wid, hx('Ctl'), cbv, opts, *params],
        'wp_unregister_widget_control': ['wp_unregister_widget_control', wid],
        '_register_widget_update_callback': ['_register_widget_update_callback', hx(rng.choice(['text', 'rss', 'x'])), cbv,
                                             {'array': rng.choice([[], [[hx('width'), 300]]])}, *params],
        '_register_widget_form_callback': ['_register_widget_form_callback', wid, hx('Frm'), cbv, opts, *params],
        'wp_get_sidebars_widgets': ['wp_get_sidebars_widgets'],
        'wp_set_sidebars_widgets': ['wp_set_sidebars_widgets', sidebars_widgets_value(rng)],
        'wp_assign_widget_to_sidebar': ['wp_assign_widget_to_sidebar', wid, hx(rng.choice(['sidebar-1', 'footer', 'wp_inactive_widgets', '', 'new']))],
        'is_dynamic_sidebar': ['is_dynamic_sidebar'],
        'is_active_sidebar': ['is_active_sidebar', rng.choice([hx('sidebar-1'), hx('Footer'), 1, 2, hx('new sidebar'), hx('')])],
        'is_active_widget': ['is_active_widget', rng.choice([False, hx('wprs_wcb_a'), hx('wprs_wcb_b')]),
                             rng.choice([False, hx('text-2'), hx('x')]), rng.choice([False, hx('text'), hx('rss'), hx('calendar')]),
                             rng.choice([True, False])],
    }
    return table[name]


def widget2_program(rng, function):
    ops = []
    if rng.random() < .8:
        ops.append(['set_option', sidebars_widgets_value(rng)])
    for _ in range(rng.choice([0, 1, 2])):
        ops.append(['register_sidebar', {'array': [[hx('id'), hx(rng.choice(['sidebar-1', 'footer', 'sidebar-2']))], [hx('name'), hx('S')]]}])
    if rng.random() < .3:
        ops.append(['set_widgets_init', True])
    for _ in range(rng.choice([1, 2, 3])):
        ops.append(w2_op(rng, rng.choice(['wp_register_sidebar_widget', 'wp_register_widget_control', '_register_widget_update_callback',
                                         '_register_widget_form_callback'])))
    for _ in range(rng.choice([1, 2, 3])):
        ops.append(w2_op(rng, function))
    ops.append(w2_op(rng, rng.choice(['wp_get_sidebars_widgets', 'is_dynamic_sidebar'])))
    return {'ops': ops, 'defaults_filter': None, 'ext': True}


MAP_SIDEBARS = ['sidebar-1', 'sidebar-2', 'footer', 'primary', 'header-widgets', 'left-bar', 'main', 'bottom', 'top-area', 'x']
MAP_WIDGETS = ['text-2', 'rss-3', 'meta-4', 'calendar-5', 'search-6', 'x-7']


def map_lists(rng, names):
    pairs = []
    for name in names:
        pairs.append((name, {'array': [[i, hx(w)] for i, w in enumerate(rng.sample(MAP_WIDGETS, rng.choice([0, 1, 2, 3])))]}))
    return pairs


def widget3_program(rng, function):
    registered = rng.sample(MAP_SIDEBARS, rng.choice([0, 1, 1, 2, 3, 4]))
    widgets = rng.sample(MAP_WIDGETS, rng.choice([0, 3, 4, 6]))
    if function == 'wp_use_widgets_block_editor':
        return {'support': rng.choice(['absent', True, False, 'array']),
                'filter': filter_spec(rng, [True, False, None, hx('x'), 1])}
    if function == 'wp_get_sidebar':
        return {'sidebars': [hx(x) for x in registered], 'id': rng.choice([hx(x) for x in MAP_SIDEBARS + ['wp_inactive_widgets', '']] + [0, None])}
    existing_names = rng.sample(MAP_SIDEBARS + ['wp_inactive_widgets', 'orphaned_widgets_1'], rng.choice([0, 1, 1, 2, 3, 4]))
    existing = {'array': [[hx(k), v] for k, v in map_lists(rng, existing_names)]}
    if rng.random() < .08:
        existing = rng.choice([None, hx('x'), {'array': []}])
    if function == '_wp_remove_unregistered_widgets':
        allowed = [hx(w) for w in rng.sample(MAP_WIDGETS, rng.choice([0, 0, 2, 3]))]
        sidebars = existing if isinstance(existing, dict) and 'array' in existing else {'array': []}
        if rng.random() < .15:
            sidebars['array'].append([hx('bad'), hx('notalist')])
        return {'lists': sidebars, 'allowed': allowed, 'widgets': [hx(w) for w in widgets]}
    mod = None
    if rng.random() < .45:
        data = {'array': [[hx(k), v] for k, v in map_lists(rng, rng.sample(MAP_SIDEBARS + ['orphaned_widgets_2'], rng.choice([1, 2, 3])))]}
        mod = {'array': [[hx('time'), 5], [hx('data'), data]]}
    return {'sidebars': [hx(x) for x in registered], 'widgets': [hx(w) for w in widgets], 'existing': existing, 'mod': mod}


def route_program(rng, function):
    ty = None
    if rng.random() < .9:
        ty = {'name': hx(rng.choice(['wprs_t1', 'book', 'x'])), 'show_in_rest': rng.choice([True, True, False, 1, 0, None]),
              'ns': rng.choice([None, hx(''), hx('my/v1'), hx('0'), hx('wp/v3')]),
              'base': rng.choice([None, hx(''), hx('books'), hx('0'), hx('a-b')])}
    item = {'ty': ty, 'filter': filter_spec(rng, [hx('/x/y'), hx(''), None, 5])}
    if function in ('rest_get_route_for_post', 'rest_get_route_for_term'):
        item['id'] = rng.choice([1, 5, 99, 12345678])
        item['exists'] = rng.random() < .85
        item['type_matches'] = rng.random() < .85
    return item


CONTEXTS = [['view'], ['edit'], ['view', 'edit'], ['view', 'edit', 'embed'], ['embed'], []]


def ctx_schema(rng, kind, depth=0):
    pairs = [('type', hx(kind))]
    if rng.random() < .8:
        pairs.append(('context', {'array': [[i, hx(c)] for i, c in enumerate(rng.choice(CONTEXTS))]}))
    if kind == 'object' and depth < 2:
        names = rng.sample(['a', 'b', 'c', 'xk'], rng.choice([1, 2, 3]))
        pairs.append(('properties', {'array': [[hx(n), ctx_schema(rng, rng.choice(['string', 'object', 'array', 'integer']), depth + 1)] for n in names]}))
        if rng.random() < .3:
            pairs.append(('patternProperties', {'array': [[hx('^x'), ctx_schema(rng, 'string', depth + 1)]]}))
        if rng.random() < .3:
            pairs.append(('additionalProperties', ctx_schema(rng, rng.choice(['string', 'object']), depth + 1)))
    if kind == 'array' and depth < 2 and rng.random() < .8:
        pairs.append(('items', ctx_schema(rng, rng.choice(['object', 'string']), depth + 1)))
    return {'array': [[hx(k), v] for k, v in pairs]}


def ctx_value(rng, kind, depth=0):
    if kind == 'string':
        return hx(rng.choice(['s', 'x', '']))
    if kind == 'integer':
        return rng.choice([1, 2, 0])
    if kind == 'object':
        if depth >= 2:
            return {'array': []}
        keys = rng.sample(['a', 'b', 'c', 'xk', 'xz', 'other'], rng.choice([0, 1, 2, 3, 4]))
        return {'array': [[hx(k), ctx_value(rng, rng.choice(['string', 'object', 'array', 'integer']), depth + 1)] for k in keys]}
    n = rng.choice([0, 1, 2])
    return {'array': [[i, ctx_value(rng, rng.choice(['object', 'string']), depth + 1)] for i in range(n)]}


def filter_context_program(rng):
    kind = rng.choice(['object', 'object', 'array'])
    schema = ctx_schema(rng, kind)
    if rng.random() < .15:
        schema = {'array': [[hx('anyOf'), {'array': [[0, ctx_schema(rng, 'object')], [1, ctx_schema(rng, 'array')]]}]]}
    elif rng.random() < .1:
        schema = {'array': [[hx('oneOf'), {'array': [[0, ctx_schema(rng, 'object')], [1, ctx_schema(rng, 'string')]]}]]}
    elif rng.random() < .1:
        schema['array'] = [p for p in schema['array'] if p[0]['hex'] != b'type'.hex()]
    return {'data': ctx_value(rng, kind), 'schema': schema, 'context': hx(rng.choice(['view', 'edit', 'embed', 'other']))}


RSS_URLS = ['http://example.com/feed', 'https://a.test/x?y=1&z=2', '<b>http://x.test</b>', 'javascript:alert(1)', ' http://a b.test ',
            '', 'feed.example.com/rss', 'ftp://f.test/x', 'http://x.test/\xc3\xa9', "http://a.test/'q'", 'mailto:a@b.co']


def rss_args(rng):
    pairs = [('number', rng.choice([1, 2, hx('3'), hx('a"b'), 7]))]
    for name, pool in [('title', [hx('T'), hx('<i>x</i> y'), hx(''), hx(' pad '), hx('a "q" & b')]),
                       ('url', [hx(u) for u in RSS_URLS]),
                       ('items', [0, 5, 10, 20, 21, -1, hx('7'), hx('abc'), None]),
                       ('show_summary', [0, 1, hx('1'), hx('0'), None, 2]),
                       ('show_author', [0, 1, hx('1'), None]),
                       ('show_date', [0, 1, hx('1'), None]),
                       ('error', [None, hx('Bad <b>feed</b>'), hx(''), hx('0')])]:
        if rng.random() < .75:
            pairs.append((name, rng.choice(pool)))
    return pairs


def widget4_program(rng, function):
    if function == 'wp_sidebar_description':
        ops = []
        for _ in range(rng.choice([1, 2, 3])):
            desc = rng.choice(['A <b>bold</b> & <script>x</script> desc', 'plain', '', 'x &amp; y &lt;', '<a href="http://x.test">l</a>', '0',
                               '<em>em</em> <p>p</p>', 'caf\xc3\xa9 <b>\xe2\x82\xac</b>'])
            ops.append(['register_sidebar', {'array': [[hx('id'), hx(rng.choice(['s1', 's2', 'sidebar-1']))], [hx('description'), hx(desc)]]}])
        for _ in range(rng.choice([1, 2])):
            ops.append(['wp_sidebar_description', rng.choice([hx('s1'), hx('s2'), hx('sidebar-1'), hx('zz'), 1, None, {'array': []}])])
        return {'ops': ops, 'defaults_filter': None}
    if function == 'wp_widget_rss_process':
        return {'rss': {'array': [[hx(k), v] for k, v in rss_args(rng) if k != 'number']}}
    if function == 'wp_widget_rss_form':
        inputs = None
        if rng.random() < .6:
            inputs = {'array': [[hx(k), rng.choice([True, False, hx('hidden'), 0, 1])]
                                for k in rng.sample(['url', 'title', 'items', 'show_summary', 'show_author', 'show_date'], rng.choice([1, 2, 3, 6]))]}
        return {'args': {'array': [[hx(k), v] for k, v in rss_args(rng)]}, 'inputs': inputs}
    ops = []
    if rng.random() < .8:
        ops.append(['set_option', sidebars_widgets_value(rng)])
    for _ in range(rng.choice([1, 2, 3])):
        settings = rng.choice([
            {'array': []}, {'array': [[hx('title'), hx('T')], [hx('count'), 3]]}, {'array': [[2, {'array': [[hx('title'), hx('a')]]}], [3, {'array': []}]]},
            {'array': [[hx('number'), 4], [5, {'array': []}]]}, {'array': [[hx('1'), {'array': []}], [hx('x'), 1]]}, None, hx(''), {'array': [[0, {'array': []}]]},
            {'array': [[hx('1.5'), 1]]}])
        ops.append(['wp_convert_widget_settings', hx(rng.choice(['text', 'rss', 'calendar', 'meta'])), hx('widget_x'), settings])
    ops.append(['wp_get_sidebars_widgets'])
    return {'ops': ops, 'defaults_filter': None, 'ext': True, 'ext2': True}


def rest_field_program(rng):
    ops = []
    for _ in range(rng.choice([1, 2, 3, 4])):
        otype = rng.choice([hx('post'), hx('user'), arr([(0, 'post'), (1, 'page')]), hx('comment'), arr([]), 5])
        args = rng.choice([None, [], [('get_callback', 'absint')], [('schema', [('type', 'string')]), ('update_callback', 'absint')],
                           [('get_callback', 'a'), ('x', 1)], 'get_callback=b'])
        if args is None:
            args = arr([])
        elif isinstance(args, str):
            args = hx(args)
        else:
            args = nest(args)
        ops.append([otype, hx(rng.choice(['a', 'b', 'meta', '5', ''])), args])
    return {'ops': ops}


def auth_program(rng, function):
    ops = []
    for _ in range(rng.choice([2, 3, 4, 6])):
        r = rng.random()
        if r < .25:
            ops.append(['cookie', hx(rng.choice(['auth_cookie_valid', 'auth_cookie_malformed', 'auth_cookie_expired', 'auth_cookie_bad_username',
                                                 'auth_cookie_bad_hash', 'auth_cookie_bad_session_token']))])
        elif r < .65:
            kind = rng.choice(['user', 'error', 'error_status', 'error_data', 'null', 'false'])
            app = rng.choice([arr([]), arr([('uuid', 'u-1')]), arr([('uuid', '')]), arr([('uuid', '0')]), arr([('name', 'n')])])
            ops.append(['collect_app', hx(kind), app])
        elif r < .9:
            ops.append(['check_errors', rng.choice([None, False, True, hx(''), 0, hx('x'), 1])])
        else:
            ops.append(['get_uuid'])
    focus = {'rest_cookie_collect_status': ['cookie', hx('auth_cookie_expired')],
             'rest_application_password_collect_status': ['collect_app', hx('error'), arr([('uuid', 'f-9')])],
             'rest_application_password_check_errors': ['check_errors', None],
             'rest_get_authenticated_app_password': ['get_uuid']}[function]
    ops.append(focus)
    ops.append(['check_errors', None])
    ops.append(['get_uuid'])
    return {'ops': ops}


def resp_data(rng):
    return rng.choice([hx('plain'), None, 5, arr([('code', 'rest_y'), ('message', 'Why'), ('data', None)]),
                       arr([('code', 'rest_x'), ('message', 'Boom'), ('data', arr([('status', 400)]))]),
                       arr([('code', 'rest_a'), ('message', 'A'), ('data', arr([('status', 404)])),
                            ('additional_errors', {'array': [[0, arr([('code', 'rest_b'), ('message', 'B'), ('data', arr([('x', 1)]))])],
                                                              [1, arr([('code', 'rest_a'), ('message', 'A2'), ('data', None)])]]})])])


def resp_op(rng, name):
    rel = hx(rng.choice(['self', 'collection', 'author', 'https://api.w.org/term', 'x']))
    href = hx(rng.choice(['http://a.test/1', 'http://a.test/2', '0', '']))
    attrs = rng.choice([arr([]), arr([('embeddable', True)]), arr([('href', 'ignored'), ('title', 'T')])])
    ops = {
        'get_data': ['get_data'], 'set_data': ['set_data', resp_data(rng)], 'get_headers': ['get_headers'],
        'set_headers': ['set_headers', arr([('X-A', 'a'), ('Link', 'l')]) if rng.random() < .6 else arr([])],
        'header': ['header', hx(rng.choice(['X-A', 'Link', 'X-B'])), hx(rng.choice(['v1', 'v2', '0'])), rng.choice([True, False])],
        'get_status': ['get_status'], 'set_status': ['set_status', rng.choice([200, 404, 500, hx('301'), -400, hx('abc'), 0, 399, 400])],
        'jsonSerialize': ['jsonSerialize'], '__construct': ['get_status'],
        'add_link': ['add_link', rel, href, attrs], 'remove_link': ['remove_link', rel, rng.choice([href, None, hx(''), hx('http://a.test/1')])],
        'add_links': ['add_links', {'array': [[rel, rng.choice([arr([('href', 'http://a.test/1'), ('title', 'T')]),
                                                                {'array': [[0, arr([('href', 'http://a.test/2')])], [1, arr([('href', 'http://a.test/3'), ('x', 1)])]]}])]]}],
        'get_links': ['get_links'],
        'link_header': ['link_header', rel, hx('http://a.test/x'), rng.choice([arr([]), arr([('title', 'A title'), ('type', 'text/html')])])],
        'get_matched_route': ['get_matched_route'], 'set_matched_route': ['set_matched_route', hx(rng.choice(['/wp/v2/posts', '']))],
        'get_matched_handler': ['get_matched_handler'], 'set_matched_handler': ['set_matched_handler', rng.choice([None, hx('cb'), arr([('callback', 'x')])])],
        'is_error': ['is_error'], 'as_error': ['as_error'], 'get_curies': ['get_curies'],
    }
    return ops[name]


def resp_program(rng, function):
    focus = function.split('::')[1]
    pool = ['get_data', 'get_status', 'add_link', 'get_links', 'header', 'get_headers', 'is_error', 'set_status', 'set_data']
    ops = [resp_op(rng, rng.choice(pool)) for _ in range(rng.choice([1, 2, 3, 5]))]
    ops.append(resp_op(rng, focus))
    ops.append(resp_op(rng, rng.choice(['get_links', 'get_headers', 'get_data'])))
    return {'data': resp_data(rng), 'status': rng.choice([200, 200, 404, 500, hx('400'), 400, 301, -404, hx('x')]),
            'headers': rng.choice([arr([]), arr([('X-A', 'a')]), arr([('Link', 'l')])]), 'ops': ops,
            'curie_filter': filter_spec(rng, [arr([(0, arr([('name', 'x'), ('href', 'http://x/{rel}')]))]), arr([]), arr([('k', 1)])]) if rng.random() < .3 else None}


def server_program(rng, function):
    focus = function.split('::')[1]
    nss = ['wp/v2', 'my/v1', 'wp/v2', 'x', '0', '']
    routes = ['/wp/v2/posts', '/my/v1/items', '/my/v1/items/(?P<id>[\\d]+)', '/x/y', '/0', '', '/wp/v2/posts']

    def handler():
        return arr([('methods', hx(rng.choice(['GET', 'POST', 'GET, post', 'put,DELETE', ' ', '']))),
                    ('callback', hx('cb')), ('permission_callback', hx('pc'))] +
                   ([('show_in_index', False)] if rng.random() < .3 else []) +
                   ([('args', arr([('id', arr([('type', hx('integer'))]))]))] if rng.random() < .4 else []))

    def route_args():
        pick = rng.random()
        if pick < .35:
            return arr([(0, handler())])
        if pick < .55:
            return arr([(0, handler()), (1, handler())])
        if pick < .8:
            return arr([('callback', hx('cb')), ('methods', hx('GET'))] + ([('schema', hx('s'))] if rng.random() < .5 else []))
        return arr([(0, handler()), ('schema', hx('route-schema'))])

    def op(name):
        ns = rng.choice(nss)
        if name == 'register_route':
            return ['register_route', hx(ns), hx(rng.choice(routes)), route_args(), rng.choice([False, False, True])]
        if name == 'get_routes':
            return ['get_routes', hx(rng.choice(nss))]
        if name == 'get_route_options':
            return ['get_route_options', hx(rng.choice(routes + ['/', '/batch/v1', '/my/v1', '/wp/v2']))]
        if name == 'get_json_encode_options':
            return ['get_json_encode_options', rng.choice([True, False])]
        if name == 'set_dispatching':
            return ['set_dispatching', rng.choice([0, 1, 2])]
        return [name]
    ops = [op('register_route') for _ in range(rng.choice([0, 1, 2, 3, 5]))]
    if focus == 'is_dispatching':
        ops.append(op('set_dispatching'))
    if focus not in ('__construct',):
        ops.append(op(focus))
    ops.append(op(rng.choice(['get_routes', 'get_namespaces'])))
    pick = rng.random()
    hook = None
    if pick < .5:
        hook = rng.choice(['rest_endpoints', 'rest_get_max_batch_size', 'rest_json_encode_options'])
    rets = {'rest_endpoints': [arr([('/a', arr([('callback', hx('cb')), ('namespace', hx('z'))]))]), arr([])],
            'rest_get_max_batch_size': [5, hx('9'), 0], 'rest_json_encode_options': [128, 0, hx('x')]}
    return {'ops': ops, 'filter_hook': hook,
            'filter': filter_spec(rng, rets[hook]) if hook else None}


def server2_program(rng, function):
    focus = function.split('::')[1]
    if focus == 'get_headers':
        keys = ['HTTP_HOST', 'HTTP_X_WP_NONCE', 'HTTP_AUTHORIZATION', 'REDIRECT_HTTP_AUTHORIZATION', 'CONTENT_TYPE',
                'CONTENT_LENGTH', 'CONTENT_MD5', 'CONTENT_X', 'REQUEST_METHOD', 'http_lower', 'HTTP_', 'PHP_SELF', 'HTTP_0']
        server = [(k, rng.choice(['v', '', '0', 'Bearer x', '12'])) for k in rng.sample(keys, rng.choice([0, 1, 3, 5, 8]))]
        return {'ops': [['get_headers', arr(server)]], 'filter_hook': None, 'filter': None}
    nss = ['wp/v2', 'my/v1', 'x']
    routes = ['/wp/v2/posts', '/my/v1/items', '/my/v1/items/(?P<id>[\\d]+)', '/x/y/(?P<a>(x))', '/x/(?P<a_b1>[a-z]+)/(?P<c>.*)',
              '/my/v1/(?P<bad', '/x/z', '/x/hidden']
    args_pool = [arr([('id', arr([('type', hx('integer')), ('required', True), ('description', hx('d')), ('callback', hx('c'))]))]),
                 arr([('s', hx('string')), ('n', 5), ('o', arr([('enum', arr([(0, hx('a')), (1, hx('b'))])), ('default', hx('a')), ('x-custom', 1)]))]),
                 arr([]), arr([('r', arr([('required', hx('0'))])), ('q', arr([('required', hx('yes')), ('minimum', 3), ('maximum', 9), ('pattern', hx('x'))]))])]

    def handler():
        h = [('methods', hx(rng.choice(['GET', 'POST', 'GET, post', 'put,DELETE', ' ', '', 'GET,GET']))),
             ('callback', hx('cb'))]
        if rng.random() < .5:
            h.append(('args', rng.choice(args_pool)))
        if rng.random() < .25:
            h.append(('show_in_index', False))
        if rng.random() < .3:
            h.append(('allow_batch', rng.choice([arr([('v1', True)]), True, False, None, hx('0')])))
        return arr(h)

    def register():
        route = rng.choice(routes)
        pick = rng.random()
        args = [(0, handler())] + ([(1, handler())] if pick < .4 else [])
        if rng.random() < .35:
            args.append(('schema', hx('wprs_server_schema')))
        if rng.random() < .3:
            args.append(('allow_batch', rng.choice([arr([('v1', True)]), True, False, None])))
        return ['register_route', hx(rng.choice(nss)), hx(route), arr(args), rng.choice([False, False, True])]
    ops = [register() for _ in range(rng.choice([1, 2, 3, 4]))]
    ctx = hx(rng.choice(['view', 'help', 'embed', '', 'HELP']))
    if focus == 'get_data_for_route':
        ops.append(['get_data_for_route', hx(rng.choice(routes + ['/', '/batch/v1', '/missing'])), ctx])
        ops.append(['get_data_for_route', hx(rng.choice(routes)), hx(rng.choice(['view', 'help']))])
    else:
        ops.append(['get_data_for_routes', hx(rng.choice(nss + ['', 'wp/v2'])), ctx])
    hook = rng.choice([None, None, 'rest_endpoints_description', 'rest_route_data'])
    rets = {'rest_endpoints_description': [arr([('namespace', hx('z'))]), arr([]), None, 5],
            'rest_route_data': [arr([('/q', arr([('namespace', hx('z'))]))]), arr([]), None]}
    return {'ops': ops, 'filter_hook': hook, 'filter': filter_spec(rng, rets[hook]) if hook else None}


def wpc_program(rng, function):
    focus = function.split('::')[1]
    n = rng.choice([1, 2, 3, 4, 5])
    comments = []
    for i in range(n):
        props = [('comment_ID', rng.choice([i + 1, hx(str(i + 1)), i + 10, hx('7'), None, 0]))]
        for name, pool in [('comment_post_ID', [hx('3'), 4, hx('0')]), ('comment_content', [hx('Hi'), hx('')]),
                           ('comment_approved', [hx('1'), hx('0'), hx('spam')]), ('user_id', [5, hx('2')]),
                           ('extra_x', [1, hx('dyn')]), ('comment_author', [hx('A'), hx('é')]),
                           ('zeta', [True, None])]:
            if rng.random() < .4:
                props.append((name, rng.choice(pool)))
        rng.shuffle(props)
        comments.append(arr(props))
    ops = []
    populated_focus = focus == 'populated_children'
    if not populated_focus:
        ops += [['populated_children', i, True] for i in range(n)]
    for _ in range(rng.choice([0, 1, 2, 4])):
        if n > 1:
            parent = rng.randrange(n - 1)
            ops.append(['add_child', parent, rng.randrange(parent + 1, n)])
    if populated_focus:
        for _ in range(rng.choice([1, 2, 3])):
            ops.append(['populated_children', rng.randrange(n), rng.choice([True, False, 0, 1, hx('0'), hx('a'), None, arr([])])])
        ops += [['to_array', i] for i in range(n)]
    elif focus == 'get_child':
        for _ in range(rng.choice([1, 2, 3])):
            ops.append(['get_child', rng.randrange(n), rng.choice([1, 2, hx('2'), hx('02'), None, True, 10, hx('7'), 0, hx(''), 3, -1])])
    elif focus == 'get_children':
        for _ in range(rng.choice([1, 2, 3])):
            args = rng.choice([arr([]), arr([('format', hx('flat'))]), arr([('format', hx('tree'))]), arr([('format', hx('FLAT'))]),
                               arr([('format', hx('flat')), ('status', hx('approve'))]), hx('format=flat'), hx('')])
            ops.append(['get_children', rng.randrange(n), args])
    elif focus == 'to_array' or focus == 'add_child':
        ops += [['to_array', i] for i in range(n)]
    else:
        ops += [['to_array', rng.randrange(n)]]
    return {'comments': comments, 'ops': ops}


WCLASS_BASES = {0: 'wprs_test_widget', 1: 'wprs_default_widget', 2: 'wprs_one', 3: 'wprs_two'}


def wclass_program(rng, function):
    focus = function.split('::')[1]
    ops = []
    bases = []
    for _ in range(rng.choice([1, 1, 2])):
        cls = rng.choice([0, 2]) if focus == 'display_callback' else rng.randrange(4)
        given = rng.choice([hx('wprs_a'), hx('WPRS_B'), hx(''), None, hx('0'), hx('wprs_a')])
        base = {'wprs_a': 'wprs_a', 'WPRS_B': 'wprs_b'}.get(given and bytes.fromhex(given['hex']).decode(), WCLASS_BASES[cls])
        bases.append(base)
        wo = rng.choice([arr([]), arr([('classname', 'custom'), ('description', 'D')]), arr([('customize_selective_refresh', True)]), hx('classname=q')])
        co = rng.choice([arr([]), arr([('width', 400)]), arr([('id_base', 'zzz'), ('height', 3)])])
        ops.append(['new', cls, given, hx(rng.choice(['Name', '', 'Ünï'])), wo, co])
    n = len(bases)

    def w():
        return rng.randrange(n)
    settings_pool = [arr([]), arr([(1, arr([('title', 'One')])), (3, arr([('title', 'Three'), ('x', 1)])), ('_multiwidget', 1)]),
                     arr([('title', 'single'), ('x', 2)]), arr([(2, arr([('title', 'Two')])), ('__i__', arr([('title', 'tmpl')])), ('_multiwidget', 1)]),
                     hx('scalar'), hx('5'), arr([('_multiwidget', 1)]), arr([('number', 4), (5, arr([('title', 'Five')]))])]
    for _ in range(rng.choice([0, 1, 2])):
        opt = rng.choice(['widget_' + b for b in sorted(set(bases))] + ['widget_wprs_alt'])
        ops.append(['set_option', hx(opt), rng.choice(settings_pool if opt != 'widget_wprs_alt' else [v for v in settings_pool if isinstance(v, dict) and 'array' in v])])
    if rng.random() < .3:
        ops.append(['set_alt', w(), hx('widget_wprs_alt')])
    if rng.random() < .3:
        ops.append(['set_sidebars', rng.choice([arr([('sidebar-1', arr([(0, hx(bases[0])), (1, hx('other-2'))])), ('array_version', 3)]),
                                                 arr([('wp_inactive_widgets', arr([])), ('s', hx('x'))]), arr([])])])

    def args():
        return arr([('before_widget', rng.choice(['<li>', '', 'b'])), ('after_widget', '</li>')])

    def instance():
        return rng.choice([arr([('title', 'T')]), arr([('title', 5)]), arr([]), arr([('reject', 1)]), arr([('title', "a\\'b")])])

    def widget_args():
        return rng.choice([1, 2, 3, hx('3'), arr([('number', 2)]), -1, hx('-1'), hx('x'), None, arr([]), 5])

    def post(i):
        b = bases[i]
        key = 'widget-' + b
        return rng.choice([
            arr([(key, arr([(2, arr([('title', "it\\'s")]))]))]), arr([(key, arr([(1, arr([('title', 'N')])), (3, arr([('title', 'M')]))]))]),
            arr([('delete_widget', 1), ('the-widget-id', hx(b + '-1'))]), arr([('delete_widget', 1)]),
            arr([('delete_widget', hx('0')), (key, arr([(4, arr([('title', 'Z')]))]))]), arr([('id_base', hx(b)), ('multi_number', 6), ('widget_number', 7)]),
            arr([('id_base', hx(b)), ('multi_number', 0), ('widget_number', hx('8'))]), arr([('id_base', hx('other'))]), arr([]),
            arr([(key, arr([(2, arr([('reject', 1)]))]))]), arr([(key, hx('notarray')), ('id_base', hx(b)), ('widget_number', 9)])])
    simple = {
        '__construct': lambda i: ['dump_props', i],
        'get_field_name': lambda i: ['get_field_name', i, hx(rng.choice(['title', 'a[b]', 'a[b][c]', '[x', 'a[', '', ']']))],
        'get_field_id': lambda i: ['get_field_id', i, hx(rng.choice(['title', 'a[b]', 'a[]', '[x]', '--a--', '', '-[-]-']))],
        '_set': lambda i: ['_set', i, rng.choice([3, hx('7'), hx('__i__'), 0, -1, hx('')])],
        '_get_display_callback': lambda i: ['_get_display_callback', i], '_get_update_callback': lambda i: ['_get_update_callback', i],
        'WP_Widget': lambda i: ['php4', i, rng.choice([hx('wprs_p'), hx('WPRS_Q'), hx(''), None, hx('0')]), hx(rng.choice(['Name', '', 'Ünï'])),
                                rng.choice([arr([]), arr([('classname', 'custom'), ('description', 'D')]), hx('classname=q')]),
                                rng.choice([arr([]), arr([('width', 400)]), arr([('id_base', 'zzz'), ('height', 3)])])],
        '_get_form_callback': lambda i: ['_get_form_callback', i], 'is_preview': lambda i: ['is_preview', i],
        'save_settings': lambda i: ['save_settings', i, rng.choice(settings_pool[:4])],
        'get_settings': lambda i: ['get_settings', i], '_register': lambda i: ['_register', i],
        '_register_one': lambda i: ['_register_one', i, rng.choice([hx('default'), 3, 0, -1])],
        'update': lambda i: ['update', i, instance(), rng.choice([arr([('title', 'old')]), arr([])])],
        'form': lambda i: ['form', i, instance()],
        'display_callback': lambda i: ['display_callback', i, args(), widget_args()],
        'form_callback': lambda i: ['form_callback', i, widget_args()],
        'update_callback': lambda i: ['update_callback', i, post(i)],
    }
    if focus in ('__construct', '_register_one', '_get_display_callback', '_get_update_callback', '_get_form_callback', '_register'):
        pre = ['_set', w(), rng.choice([2, 5])]
        if rng.random() < .5:
            ops.append(pre)
    if focus in ('display_callback', 'form_callback', 'update_callback', 'get_settings') and rng.random() < .7:
        ops.append(['_register', w()])
    if focus == 'display_callback' and rng.random() < .75:
        ops.append(['set_option', hx('widget_' + bases[0]), settings_pool[1]])
        ops.append(['display_callback', 0, args(), rng.choice([1, 3, hx('3'), arr([('number', 3)]), arr([('number', 1)])])])
    ops.append(simple[focus](w()))
    if focus == 'update_callback' or rng.random() < .3:
        ops.append(['get_settings', w()])
    ops.append(['dump_props', w()])
    hook = None
    spec = None
    if focus in ('display_callback', 'update_callback', 'form_callback', 'form') and rng.random() < .5:
        hook = {'display_callback': 'widget_display_callback', 'update_callback': 'widget_update_callback',
                'form_callback': rng.choice(['widget_form_callback', 'in_widget_form']), 'form': None}[focus]
        if hook:
            spec = filter_spec(rng, [False, arr([('title', 'F')]), None])
            if hook == 'in_widget_form' and spec and 'ret' in spec:
                spec = {'pass': True}
    return {'ops': ops, 'filter_hook': hook if spec else None, 'filter': spec}


def wfactory_program(rng, function):
    focus = function.split('::')[1]
    bases = ['wprs_a', 'wprs_b', 'wprs_x', 'wprs_fa']
    ops = [['factory_new']]
    n = 0
    for _ in range(rng.choice([1, 2, 3])):
        ops.append(['new', rng.randrange(2), hx(rng.choice(bases)), hx('N')])
        n += 1
    if rng.random() < .4:
        ops.append(['set_option', hx(rng.choice(['widget_wprs_a', 'widget_wprs_fa', 'widget_wprs_b'])),
                    arr([(1, arr([('title', 'One')])), (4, arr([('title', 'Four')])), ('_multiwidget', 1)])])
    for _ in range(rng.choice([0, 1, 2, 3])):
        kind = rng.random()
        if kind < .5:
            ops.append(['register_obj', rng.randrange(n)])
        elif kind < .8:
            ops.append(['register_class', hx(rng.choice(['Wprs_Factory_A', 'Wprs_Factory_B']))])
        elif kind < .9:
            ops.append(['unregister_obj', rng.randrange(n)])
        else:
            ops.append(['unregister_class', hx(rng.choice(['Wprs_Factory_A', 'Wprs_Factory_B', 'Missing']))])
    if rng.random() < .4:
        ops.append(['preregister', hx(rng.choice(['wprs_a-1', 'wprs_fb-3', 'wprs_x', 'other-2']))])
    ids = [hx(b) for b in bases + ['wprs_fb', 'nope', '']]
    ops.append({'__construct': ['has_init'], 'register': ['register_obj', rng.randrange(n)],
                'unregister': ['unregister_obj', rng.randrange(n)], '_register_widgets': rng.choice([['register_widgets'], ['do_init']]),
                'WP_Widget_Factory': rng.choice([['factory_php4'], ['factory_php4']]),
                'get_widget_object': ['get_widget_object', rng.choice(ids)], 'get_widget_key': ['get_widget_key', rng.choice(ids)]}[focus])
    if focus in ('get_widget_object', 'get_widget_key', 'register', 'unregister'):
        ops.append(['get_widget_key', rng.choice(ids)])
    ops.append(['dump'])
    return {'ops': ops}


def wruntime_program(rng, function):
    ops = []
    sidebars = []
    for i in range(rng.choice([1, 2])):
        sid = rng.choice(['sidebar-1', 'footer', 'sidebar-2', 'Side Bar'])
        args = [('id', sid), ('name', rng.choice(['Main Sidebar', 'Footer Area', 'Side Bar']))]
        if rng.random() < .5:
            args.append(('before_sidebar', rng.choice(['<div id="%1$s" class="%2$s">', '<aside>', ''])))
            args.append(('after_sidebar', rng.choice(['</div>', '', '</aside>'])))
        if rng.random() < .4:
            args.append(('before_widget', rng.choice(['<section id="%1$s" class="%2$s">', '<li>', '<p class="%2$s">'])))
        if rng.random() < .3:
            args.append(('class', 'extra'))
        ops.append(['register_sidebar', arr(args)])
        sidebars.append(sid)
    if rng.random() < .8:
        ops.append(['set_option', hx('widget_wprs_da'), arr([(1, arr([('title', 'A1')])), (2, arr([('title', 'A2')])), ('_multiwidget', 1)])])
    if rng.random() < .5:
        ops.append(['set_option', hx('widget_wprs_db'), arr([(3, arr([('title', 'B3')])), ('_multiwidget', 1)])])
    classes = ['Wprs_Dyn_A', 'Wprs_Dyn_B']
    for _ in range(rng.choice([1, 2, 2, 3])):
        ops.append(['register_widget', hx(rng.choice(classes))])
    if function == 'unregister_widget' or rng.random() < .15:
        ops.append(['unregister_widget', hx(rng.choice(classes + ['Missing']))])
    if function in ('register_widget', 'unregister_widget'):
        ops.append(['keys'])
    ops.append(['init'])
    for _ in range(rng.choice([0, 1, 2])):
        cb = rng.choice(['wprs_dyn_cb', 'wprs_dyn_cb', 'wprs_wcb_a', 'not_a_function'])
        opts = rng.choice([arr([]), arr([('classname', 'plain')]), arr([('classname', arr([(0, 'c1'), (1, 'c2')]))])])
        params = rng.choice([[], [arr([('number', 4)])], [arr([('number', 5)]), hx('x')]])
        ops.append(['preregister', hx(rng.choice(['plain-1', 'other', 'wprs_da-9'])), hx('Plain'), hx(cb), opts] + params)
    ids = ['wprs_da-1', 'wprs_da-2', 'wprs_db-3', 'plain-1', 'other', 'missing-1', 'wprs_da-9', 'wprs_da-1', 'wprs_db-1']
    sw = []
    for sid in sidebars + ['wp_inactive_widgets']:
        if rng.random() < .85:
            sw.append((sid, arr([(i, hx(x)) for i, x in enumerate(rng.sample(ids, rng.choice([0, 2, 3, 4, 5])))])))
    sw.append(('array_version', 3))
    ops.append(['set_sidebars', arr(sw)])
    if function == 'the_widget':
        for _ in range(rng.choice([1, 2])):
            ops.append(['the_widget', hx(rng.choice(classes + ['Missing'])),
                        rng.choice([arr([]), arr([('title', 'Inst')]), hx('title=Q'), arr([('title', 5)])]),
                        rng.choice([arr([]), arr([('before_widget', '<aside class="%s">')]), arr([('before_widget', '<b>')]), hx('after_widget=x')])])
    else:
        for _ in range(rng.choice([1, 2])):
            ops.append(['dynamic_sidebar', rng.choice([hx(sidebars[0])] * 4 + [1, 2, hx('sidebar-1'), hx('Footer Area'), hx('footer'), hx('Main Sidebar'), hx('nope'), hx('Side Bar')])])
    hooks = {'the_widget': ['the_widget', 'widget_display_callback', 'doing_it_wrong_run'],
             'dynamic_sidebar': ['dynamic_sidebar_before', 'dynamic_sidebar_after', 'dynamic_sidebar_has_widgets', 'dynamic_sidebar_params', 'dynamic_sidebar'],
             'register_widget': [], 'unregister_widget': []}[function]
    hook = rng.choice(hooks) if hooks and rng.random() < .6 else None
    spec = None
    if hook:
        spec = {'pass': True}
        if hook == 'dynamic_sidebar_has_widgets' and rng.random() < .5:
            spec = {'ret': rng.choice([True, hx('yes'), 0])}
        if hook == 'widget_display_callback' and rng.random() < .5:
            spec = {'ret': rng.choice([False, arr([('title', 'F')])])}
    return {'ops': ops, 'filter_hook': hook, 'filter': spec}


def rroute_program(rng, function):
    nss = ['my/v1', 'my/v1', '/my/v1/', '', '0', 'x/', 'x']
    routes = ['/items', 'items/(?P<id>[\\d]+)', '', '/a/(?P<x>[a-z]+)(?:/(?P<y>\\d+))?', '/', 'items/']

    def handler():
        h = [('methods', hx(rng.choice(['GET', 'POST, PUT', 'OPTIONS', 'GET,DELETE']))), ('callback', hx('cb'))]
        if rng.random() < .7:
            h.append(('permission_callback', hx('__return_true')))
        if rng.random() < .5:
            h.append(('args', rng.choice([arr([('id', arr([('type', hx('integer')), ('required', True)]))]), arr([(0, arr([('type', 'x')]))]),
                                          arr([('bad', hx('notarray'))]), arr([])])))
        return arr(h)

    def route_args():
        pick = rng.random()
        if pick < .35:
            items = handler()['array']
        elif pick < .7:
            items = [[0, handler()]] + ([[1, handler()]] if rng.random() < .5 else [])
        else:
            items = [[0, handler()], [{'hex': b'schema'.hex()}, hx('wprs_server_schema')]]
        if rng.random() < .4:
            items = items + [[{'hex': b'args'.hex()}, rng.choice([arr([('page', arr([('type', 'integer'), ('default', 1)]))]), arr([('z', 5)])])]]
        return {'array': items}
    ops = []
    for _ in range(rng.choice([1, 2, 3, 4])):
        ops.append(['register_rest_route', hx(rng.choice(nss)), hx(rng.choice(routes)), route_args(), rng.choice([False, False, True])])
    if function == 'rest_handle_options_request':
        for _ in range(rng.choice([1, 2])):
            ops.append(['options', rng.choice([None, None, hx(''), hx('x'), 0]), hx(rng.choice(['OPTIONS', 'OPTIONS', 'GET'])),
                        hx(rng.choice(['/my/v1/items', '/my/v1/items/5', '/x/a/q', '/x/a/q/7', '/nope', '/my/v1', '/MY/V1/ITEMS', '/0/items']))])
    elif function == 'wp_is_rest_endpoint':
        ops.append(['is_rest_endpoint', rng.choice([0, 1, 2])])
    elif function == 'WP_REST_Server::check_authentication':
        ops.append(['check_authentication'])
    ops.append(['get_routes'])
    hook = {'wp_is_rest_endpoint': 'wp_is_rest_endpoint', 'WP_REST_Server::check_authentication': 'rest_authentication_errors'}.get(function)
    spec = None
    if hook and rng.random() < .6:
        spec = filter_spec(rng, [True, False, hx('x'), arr([('code', 'e')]), 0, None]) or {'pass': True}
    return {'ops': ops, 'init': rng.random() < .7, 'filter_hook': hook if spec else None, 'filter': spec}


def wcq_program(rng, function):
    focus = function.split('::')[1]
    queries = [arr([]), hx(''), None, hx('number=5&order=ASC'), arr([('post_id', 5), ('status', 'approve')]),
               arr([('orderby', 'comment_date_gmt'), ('extra', 1), ('order', hx('asc'))]), hx('0'), 0, hx('type=pings&paged=2'),
               arr([('date_query', arr([('after', '2020-01-01')])), ('count', True)])]
    orders = [hx('ASC'), hx('asc'), hx('Asc'), hx('DESC'), hx(''), hx('0'), None, 5, arr([]), hx(' asc'), hx('ascending'), True]
    ops = []
    if focus in ('parse_query', '__construct'):
        for _ in range(rng.choice([1, 2, 3])):
            ops.append(['parse_query', rng.choice(queries)])
    elif focus == 'parse_order':
        ops += [['parse_order', rng.choice(orders)] for _ in range(rng.choice([1, 2, 4]))]
    else:
        ops += [['__call', hx(rng.choice(['foo', 'get_comments_sql', 'parse_orderby', 'xyz']))] for _ in range(rng.choice([1, 2]))]
    return {'ops': ops}


def core_widget_program(rng, function, n):
    sidebars = [None, arr([]), arr([('sidebar-1', arr([(0, 'recent-comments-2')])), ('array_version', 3)]),
                arr([('wp_inactive_widgets', arr([(0, 'recent-comments-3')])), ('array_version', 3)]),
                arr([('sidebar-1', arr([(0, 'search-2'), (1, 'recent-comments')])), ('array_version', 3)]),
                arr([('orphaned_widgets_1', arr([(0, 'recent-comments-4')]))])]
    return {'class': function.split('::')[0], 'sidebars': sidebars[n % len(sidebars)]}


def cw_program(rng, function):
    focus = function.split('::')[1]
    widget_ids = ['search-2', 'text-3', 'custom-4', 'wprs_wide-5', 'archives', 'a-b-12', '-3', 'x-', 'calendar-007', 'big-99999999999999999999']
    setting_ids = ['widget_search[2]', 'widget_text', 'widget_a[b]', 'widget_[3]', 'sidebars_widgets[sidebar-1]', 'sidebars_widgets[]',
                   'widget_x[03]', 'other', 'widget_', 'widget_a[1]\n', 'sidebars_widgets[a]]']
    sidebars = ['sidebar-1', 'footer']
    ops = [['register_sidebar', hx(s)] for s in sidebars]
    for wid in rng.sample(['custom-4', 'wprs_wide-5', 'search-2', 'text-3'], rng.choice([0, 1, 2, 3])):
        ops.append(['control', hx(wid), rng.choice([250, 251, 400, hx('300'), hx('wide'), 0])])
    for wid in rng.sample(['search-2', 'text-3', 'custom-4'], rng.choice([0, 1, 2])):
        ops.append(['widget', hx(wid)])
    for cls in rng.sample(['WP_Widget_Archives', 'WP_Widget_Links', 'WP_Widget_Search', 'Wprs_Factory_A'], rng.choice([0, 1, 2, 3])):
        ops.append(['register_widget', hx(cls)])
    wid = lambda: hx(rng.choice(widget_ids))
    sid = lambda: hx(rng.choice(sidebars + ['nope', '']))
    simple = {
        'get_setting_id': lambda: [['get_setting_id', wid()]],
        'parse_widget_id': lambda: [['parse_widget_id', wid()]],
        'parse_widget_setting_id': lambda: [['parse_widget_setting_id', hx(rng.choice(setting_ids))]],
        'get_setting_type': lambda: [['get_setting_type', hx(rng.choice(setting_ids))]],
        'is_wide_widget': lambda: [['is_wide_widget', hx(rng.choice(['custom-4', 'wprs_wide-5', 'search-2', 'text-3', 'none-1']))]],
        'sanitize_sidebar_widgets': lambda: [['sanitize_sidebar_widgets', rng.choice([arr([(0, 'Search-2'), (1, 'a b<c>'), (2, 5)]), hx('Text-3'), arr([]), None])]],
        'sanitize_sidebar_widgets_js_instance': lambda: [['sanitize_sidebar_widgets_js_instance', arr([(0, 'search-2'), (1, 'zzz'), (2, 'text-3'), (5, 'custom-4')])]],
        'tally_rendered_widgets': lambda: [['tally_rendered_widgets', arr([('id', rng.choice(['search-2', 'x']))])], ['is_widget_rendered', hx('search-2')]],
        'is_widget_rendered': lambda: [['tally_rendered_widgets', arr([('id', 'text-3')])], ['is_widget_rendered', wid()], ['is_widget_rendered', hx('text-3')]],
        'is_sidebar_rendered': lambda: [['tally_sidebars_via_dynamic_sidebar_calls', True, sid()], ['is_sidebar_rendered', sid()]],
        'tally_sidebars_via_is_active_sidebar_calls': lambda: [['tally_sidebars_via_is_active_sidebar_calls', rng.choice([True, False, hx('x')]), sid()]],
        'tally_sidebars_via_dynamic_sidebar_calls': lambda: [['tally_sidebars_via_dynamic_sidebar_calls', rng.choice([True, False, 0]), sid()]],
        'get_selective_refreshable_widgets': lambda: [['get_selective_refreshable_widgets'], ['register_widget', hx('WP_Widget_Calendar')], ['get_selective_refreshable_widgets']],
        'is_widget_selective_refreshable': lambda: [['is_widget_selective_refreshable', hx(rng.choice(['archives', 'links', 'search', 'wprs_fa', 'nope']))]],
        'get_setting_args': lambda: [['get_setting_args', hx(rng.choice(setting_ids)), rng.choice([arr([]), arr([('transport', 'x'), (0, 'z')]), arr([('default', 5)])])]],
        'start_dynamic_sidebar': lambda: [['start_dynamic_sidebar', sid()], ['start_dynamic_sidebar', hx('sidebar-1')]],
        'end_dynamic_sidebar': lambda: [['start_dynamic_sidebar', hx('footer')], ['end_dynamic_sidebar', sid()]],
        'filter_dynamic_sidebar_params': lambda: [['start_dynamic_sidebar', hx(rng.choice(sidebars))]] +
            ([['set_context_number', rng.choice([3, None, hx('7')])]] if rng.random() < .3 else []) +
            [['filter_dynamic_sidebar_params', arr([(0, arr([('id', rng.choice(sidebars + ['nope'])), ('widget_id', rng.choice(['search-2', 'a"b&c'])),
                                                              ('before_widget', rng.choice(['<li id="x">', '<section>', 'no tag', '<1x>', '<div class="w">'])),
                                                              ('name', 'N')])), (1, arr([('number', 2)]))])]],
        'filter_wp_kses_allowed_data_attributes': lambda: [['start_dynamic_sidebar', hx('sidebar-1')],
            ['filter_dynamic_sidebar_params', arr([(0, arr([('id', 'sidebar-1'), ('widget_id', 'w-1'), ('before_widget', rng.choice(['<li>', '<aside class="a">']))]))])],
            ['filter_wp_kses_allowed_data_attributes', rng.choice([arr([]), arr([('li', arr([('class', True)]))]), arr([('aside', arr([('id', True)]))])])]],
        'filter_sidebars_widgets_for_rendering_widget': lambda: ([['set_rendering', wid(), sid()]] if rng.random() < .7 else []) +
            [['filter_sidebars_widgets_for_rendering_widget', rng.choice([arr([('sidebar-1', arr([(0, 'a')])), ('footer', arr([]))]), arr([])])]],
        'is_option_capture_ignored': lambda: [['is_option_capture_ignored', hx(rng.choice(['_transient_x', 'wprs_cap_a', '_transient', 'x_transient_']))]],
    }
    capture = [['start_capturing_option_updates'], ['update_option', hx('wprs_cap_a'), hx('one')], ['update_option', hx('wprs_cap_b'), arr([('k', 'v')])],
               ['update_option', hx('_transient_wprs_cap'), hx('t')], ['get_option', hx('wprs_cap_a')], ['get_captured_options'],
               ['count_captured_options'], ['get_captured_option', hx('wprs_cap_a'), hx('d')], ['get_captured_option', hx('zz'), hx('d')]]
    if focus in simple:
        ops += simple[focus]()
    else:
        pre = rng.choice([[], [['update_option', hx('wprs_cap_a'), hx('base')]]])
        ops += pre + capture[:rng.choice([1, 2, 4, 6, 9])]
        ops.append({'get_captured_options': ['get_captured_options'], 'get_captured_option': ['get_captured_option', hx('wprs_cap_b'), hx('dflt')],
                    'count_captured_options': ['count_captured_options'], 'start_capturing_option_updates': ['start_capturing_option_updates'],
                    'stop_capturing_option_updates': ['stop_capturing_option_updates'],
                    'capture_filter_pre_update_option': ['capture_filter_pre_update_option', hx('new'), hx(rng.choice(['wprs_cap_a', '_transient_wprs_cap'])), hx('old')],
                    'capture_filter_pre_get_option': ['capture_filter_pre_get_option', hx(rng.choice(['wprs_cap_a', 'wprs_cap_b', 'zz'])), hx('fallback')]}[focus])
        ops += [['get_option', hx('wprs_cap_a')], ['get_option', hx('wprs_cap_b')]]
    hook = {'is_wide_widget': 'is_wide_widget_in_customizer', 'get_setting_args': 'widget_customizer_setting_args'}.get(focus)
    spec = filter_spec(rng, [True, False, arr([('x', 1)])]) if hook else None
    return {'ops': ops, 'supports': rng.random() < .6, 'filter_hook': hook if spec else None, 'filter': spec}


def cm_program(rng, function):
    focus = function.split('::')[1]
    n = rng.choice([1, 2, 3])
    urls = ['https://www.youtube.com/watch?v=x', 'http://youtu.be/abc', 'https://vimeo.com/1', ' https://youtube.com/watch ', '',
            'javascript:alert(1)', 'youtube.com/watch', 'https://www.youtu.be/q', 'HTTPS://youtube.com/watch', 'example.com/a b']
    ops = {
        '_sanitize_header_textcolor': lambda: ['header_textcolor', hx(rng.choice(['blank', 'fff', '#abc', 'ABCDEF', 'xyz', '', '##123', '0', '1234'])),
                                               # add_theme_support() defines HEADER_TEXTCOLOR once per process: one default only.
                                               rng.choice([None, hx('333')])],
        '_sanitize_background_setting': lambda: ['background', hx(rng.choice(['repeat', 'repeat-x', 'fixed', 'left', 'top', 'cover', 'fit', 'bogus',
                                                                               'http://x.test/a b.png', '', 'javascript:x'])),
                                                 hx(rng.choice(['background_repeat', 'background_attachment', 'background_position_x', 'background_position_y',
                                                                'background_size', 'background_preset', 'background_image', 'background_image_thumb', 'other']))],
        '_validate_external_header_video': lambda: ['external_valid', hx(rng.choice(urls))],
        '_sanitize_external_header_video': lambda: ['external_sanitize', hx(rng.choice(urls))],
        '_cmp_priority': lambda: ['cmp', rng.choice([10, 20, 10]), rng.choice([1, 2, 3]), rng.choice([10, 5, 30]), rng.choice([1, 4])],
        'customize_preview_html5': lambda: ['stub', hx('customize_preview_html5')],
        'customize_preview_base': lambda: ['stub', hx('customize_preview_base')],
        'customize_preview_signature': lambda: ['stub', hx('customize_preview_signature')],
        'remove_preview_signature': lambda: ['remove_sig', rng.choice([None, hx('cb'), arr([(0, 'a')])])],
        'wp_redirect_status': lambda: ['redirect_status', rng.choice([302, 301, hx('307')]), rng.choice([True, False])],
        'set_autofocus': lambda: ['autofocus', rng.choice([arr([('panel', 'p'), ('section', 5), ('control', 'c'), ('x', 'y')]), arr([]),
                                                            arr([('control', 'c'), ('panel', arr([]))]), arr([('section', 's')])])],
        'settings_previewed': lambda: ['settings_previewed'],
        'doing_ajax': lambda: ['doing_ajax', rng.choice([None, hx('save'), hx(''), hx('other')]), rng.choice([True, False, True]),
                               rng.choice([None, hx('save'), hx('sa\\ve'), hx('other')])],
    }
    return {'ops': [ops[focus]() for _ in range(n)]}


def rssw_program(rng, function):
    number = rng.choice([2, 3, hx('__i__'), -1, 7])
    insts = [arr([]), arr([('title', 'Feed <b>x</b>'), ('url', 'http://example.org/feed'), ('items', 5), ('show_summary', 1)]),
             arr([('url', 'https://e.test/rss?a=1&b=2'), ('items', 25), ('error', 'Oops <i>bad</i>'), ('show_date', True)]),
             arr([('title', 'T'), ('items', '3'), ('show_author', 1)]), arr([('url', 'javascript:alert(1)')])]
    if function.endswith('::form'):
        return {'op': 'form', 'number': number, 'instance': rng.choice(insts)}
    new = rng.choice(insts)
    olds = [arr([]), new, arr([('url', 'http://example.org/feed')])]
    old = rng.choice(olds)
    # Only programs whose URL is unchanged: a new URL makes wp_widget_rss_process() fetch the feed.
    new_url = dict((bytes.fromhex(k['hex']).decode() if isinstance(k, dict) else k, v) for k, v in new['array']).get('url')
    old_url = dict((bytes.fromhex(k['hex']).decode() if isinstance(k, dict) else k, v) for k, v in old['array']).get('url')
    if new_url is not None and new_url != old_url:
        old = new
    return {'op': 'update', 'number': number, 'new': new, 'old': old}


def note_html(rng):
    parts = ['<p>', 'text ', 'more text', '<mark class="wp-note" data-id="1">', '<mark class="wp-note-foo">', '<mark>', '<mark class="a wp-note b" data-id="2">',
             '</mark>', '</mark>', '</MARK >', '<MARK CLASS="WP-NOTE">', '<b>', '</b>', '<!-- </mark> -->', '<a title="</mark>">x</a>',
             '<mark class=wp-note>', '<mark class="wp-note" />', '<br>', '&amp; ', '</p>', '<mark\tclass="wp-note">', '<mark data-x="wp-note">']
    return ''.join(rng.choice(parts) for _ in range(rng.randint(1, 12)))


def from_url_program(rng):
    pretty = rng.random() < .5
    urls = ['http://x.test/wp-json/wp/v2/posts?per_page=2&page=3', 'http://x.test/wp-json/', 'http://x.test/wp-json',
            'http://x.test/wp-json/wp/v2/posts/5#frag', 'http://x.test/index.php?rest_route=/wp/v2/pages&context=edit',
            'http://x.test/index.php?rest_route=', 'http://x.test/?rest_route=/a/b&x[]=1&x[]=2', 'http://other.test/wp-json/wp/v2/x',
            'http://x.test/wp-json/wp/v2/a%20b?q=%2F', 'http://x.test/index.php?rest_route=0', 'http://x.test/wp-json/a?rest_route=/b',
            'http://x.test/plain', 'http://x.test/wp-json/wp/v2/users?search=a+b&_fields=id,name']
    spec = filter_spec(rng, [False, hx('x'), None]) if rng.random() < .3 else None
    return {'pretty': pretty, 'url': hx(rng.choice(urls)), 'filter': spec}


def programs(function):
    rng = random.Random(20261125 + list(COUNTS).index(function))
    out = []
    for n in range(COUNTS[function]):
        if function == 'get_comment_statuses':
            item = {}
        elif function == 'get_default_comment_status':
            item = {
                'post_type': hx(rng.choice(POST_TYPES)), 'comment_type': hx(rng.choice(COMMENT_TYPES)),
                'comment_status': rng.choice(STATUS_OPTIONS), 'ping_status': rng.choice(STATUS_OPTIONS),
                'filter': filter_spec(rng, [hx('open'), hx('closed'), None, 5, hx('')]),
            }
        elif function == 'separate_comments':
            types = [rng.choice(TYPE_POOL) for _ in range(rng.choice([0, 1, 2, 3, 5, 8, 12]))]
            item = {'types': [None if t is None else hx(t) for t in types]}
        elif function == 'wp_get_comment_fields_max_lengths':
            item = {'filter': filter_spec(rng, [
                arr([('comment_author', 10), ('comment_author_email', 20), ('comment_author_url', 30), ('comment_content', 40)]),
                arr([]), 5, None, hx('x'), True,
                arr([('comment_author', 245), ('comment_content', 65525), ('extra', 1)]),
            ])}
        elif function == 'wp_check_comment_data_max_lengths':
            small = rng.random() < .6
            limits = {'comment_author': 245, 'comment_author_email': 100, 'comment_author_url': 200,
                      'comment_content': 65525}
            filt = None
            if small:
                limits = {k: rng.choice([0, 1, 5, 10, 33]) for k in limits}
                shown = {k: (str(v) if rng.random() < .2 else v) for k, v in limits.items()}
                filt = {'ret': arr(list(shown.items()))}
                limits = {k: int(v) for k, v in shown.items()}
            data = []
            for field in limits:
                if rng.random() < .65:
                    limit = limits[field]
                    length = max(0, limit + rng.choice([-2, -1, 0, 0, 1, 1, 2])) if (small or limit < 1000) else 40
                    pick = rng.random()
                    if pick < .12:
                        value = None
                    elif pick < .2:
                        value = rng.choice([0, 123, True, False])
                    else:
                        value = hx(string_of(rng, length))
                    data.append((field, value))
            if n == 0 and not small:
                filt = None
                data = [('comment_content', hx(string_of(rng, 65525)))]
            if n == 1 and not small:
                filt = None
                data = [('comment_content', hx(string_of(rng, 65526)))]
            item = {'data': arr(data), 'filter': filt}
        elif function == 'wp_check_comment_disallowed_list':
            picks = [rng.choice(KEYS) for _ in range(rng.choice([0, 1, 1, 2, 3, 5]))]
            raw = b'\n'.join(k if isinstance(k, bytes) else k.encode() for k in picks)
            if rng.random() < .1:
                raw = b'\xff' + raw
            item = {
                'keys': hx(raw),
                'fields': [hx(rng.choice(SUBJECTS) if rng.random() < .85 else '') for _ in range(6)],
                'listen': rng.random() < .3, 'listen_deprecated': rng.random() < .3,
            }
            if rng.random() < .4:
                word = rng.choice([s for s in KEYS if isinstance(s, str) and s.strip() and s.strip() != '0'])
                item['keys'] = hx(word)
                item['fields'][rng.randrange(6)] = hx(rng.choice([word, word.upper(), word.lower(), '<b>' + word + '</b>',
                                                                  'pre ' + word + ' post']))
        elif function == 'privacy_ping_filter':
            item = {'blog_public': rng.choice(BLOG_PUBLIC), 'sites': rng.choice(SITES)}
        elif function == 'wp_should_disable_pings_for_environment':
            item = {'filter': filter_spec(rng, [True, False, None, hx('yes'), 0, 1])}
        elif function == 'wp_maybe_disable_xmlrpc_pingback_for_environment':
            methods = [('pingback.ping', hx('x')), ('pingback.extensions.getPingbacks', hx('y')),
                       ('wp.getPosts', hx('z')), ('demo.sayHello', 0)]
            rng.shuffle(methods)
            item = {'methods': arr(methods[:rng.choice([0, 1, 2, 3, 4])]),
                    'filter': filter_spec(rng, [True, False, None, 1, 0, hx('')])}
        elif function == 'wp_cache_set_comments_last_changed':
            prev = rng.choice([None, '0.10000000 1600000000', '0.50000000 1700000000'])
            item = {'prev': prev.encode().hex() if prev is not None else None}
        elif function == 'wp_lazyload_comment_meta':
            item = {'comment_ids': rng.choice([[], [1], [1, 2, 3], [5, 2, 5, 8]])}
        elif function == 'wp_throttle_comment_flood':
            last = 1_700_000_000 + rng.randint(0, 5)
            delta = rng.choice([-5, 0, 1, 14, 15, 16, 100, 14.9, 15.0, 15.1, 14.999, 3600])
            new = last + delta
            conv = lambda x: rng.choice([x, hx(str(x)), x]) if isinstance(x, int) else x
            item = {'block': rng.choice([False, True, 0, 1, hx('x'), hx(''), hx('0'), None, 2.5, hx('false'), 0.0]),
                    'last': conv(last), 'new': conv(new)}
        elif function == 'wp_transition_comment_status':
            item = {'new': val(rng.choice(STATUS_POOL)), 'old': val(rng.choice(STATUS_POOL)),
                    'comment_type': hx(rng.choice(['comment', 'pingback', 'trackback', '', 'note', 'a b', 'review'])),
                    'comment_id': rng.choice([1, 5, 99, 0, hx('7'), hx('')])}
        elif function == '_clear_modified_cache_on_transition_comment_status':
            primed = [tz for tz in ('server', 'gmt', 'blog', 'other') if rng.random() < .7]
            item = {'primed': primed, 'new': val(rng.choice(STATUS_POOL + ['approved'] * 6)),
                    'old': val(rng.choice(STATUS_POOL + ['approved'] * 3))}
        elif function == '_close_comments_for_old_post':
            item = {'open': rng.choice([True, False, True, True, hx('open'), 1, 0, None]),
                    'close_old': val(rng.choice(CLOSE_OPTIONS)), 'days': val(rng.choice(CLOSE_DAYS)),
                    'post_type': hx(rng.choice(CLOSE_POST_TYPES)), 'post_date_gmt': hx(rng.choice(OLD_DATES)),
                    'filter': filter_spec(rng, [arr([(0, 'post'), (1, 'page')]), arr([]), arr([(0, 'attachment')]),
                                                arr([(0, 'custom'), (1, 'post')])])}
        elif function == '_close_comments_for_old_posts':
            posts = [{'post_type': hx(rng.choice(CLOSE_POST_TYPES)), 'post_date_gmt': hx(rng.choice(OLD_DATES)),
                      'comment_status': hx(rng.choice(['open', 'closed'])), 'ping_status': hx(rng.choice(['open', 'closed']))}
                     for _ in range(rng.choice([0, 1, 1, 1, 2, 3]))]
            item = {'posts': posts, 'singular': rng.random() < .75, 'close_old': val(rng.choice(CLOSE_OPTIONS)),
                    'days': val(rng.choice(CLOSE_DAYS)),
                    'filter': filter_spec(rng, [arr([(0, 'post'), (1, 'page')]), arr([]), arr([(0, 'attachment')])])}
        elif function == 'get_comment_pages_count':
            parents = [0, 0, 0, 0, 1, 2, 0, hx('0'), hx(''), hx('3'), None, 5, 0, 7]
            comments = [rng.choice(parents) for _ in range(rng.choice([0, 1, 2, 5, 8, 11, 20]))]
            query_comments = [rng.choice(parents) for _ in range(rng.choice([0, 0, 3, 7]))]
            item = {'comments': rng.choice([None, comments, comments, []]) if rng.random() < .8 else None,
                    'per_page': rng.choice([None, None, 0, 1, 2, 3, 5, 10, -1, -3]),
                    'threaded': rng.choice([None, None, True, False, 0, 1]),
                    'max_pages': rng.choice([0, 0, 0, 0, 0, 3, 7, hx('4')]),
                    'query_comments': query_comments,
                    'query_per_page': rng.choice([None, None, 0, 2, 4, 20, hx('3'), hx('')]),
                    'page_comments': rng.choice([hx('1')] * 6 + [hx('0'), hx(''), 1, 0, None]),
                    'option_per_page': rng.choice([hx('2'), hx('3'), hx('4'), hx('10'), hx('0'), hx(''), 5, 0, hx('3')]),
                    'thread_comments': rng.choice([hx('1'), hx('0'), hx(''), 1, 0])}
            item['comments'] = None if item['comments'] is None else [val(c) for c in item['comments']]
            item['query_comments'] = [val(c) for c in item['query_comments']]
        elif function == 'wp_maybe_disable_outgoing_pings_for_environment':
            item = {'filter': filter_spec(rng, [True, False, None, 1, 0, hx('')])}
        elif function == 'wp_check_comment_flood':
            base = 1_700_000_000
            lasttime = rng.choice([None, None, '', '0', *[
                '2023-11-14 22:13:%02d' % sec for sec in (0, 5, 20, 30, 59)]])
            new = rng.choice(['2023-11-14 22:13:20', '2023-11-14 22:13:00', '2023-11-14 22:14:30', '2023-11-14 22:20:00', '2023-11-14 22:12:00'])
            item = {'is_flood': rng.choice([False, True, 0, None, hx('x'), 1, hx('0')]), 'can_moderate': False,
                    'avoid_die': True, 'date': hx(new), 'lasttime': None if lasttime is None else hx(lasttime),
                    'filter': filter_spec(rng, [True, False, None, 1, 0]), 'listen': rng.random() < .5}
        elif function in ('wp_defer_comment_counting', 'wp_update_comment_count'):
            steps = []
            for _ in range(rng.choice([1, 2, 3, 5, 7])):
                if rng.random() < .4:
                    steps.append(['defer', rng.choice([True, False, None, None])])
                else:
                    steps.append(['update', rng.choice([None, 0, 990001, 990001, 990002, 990003, 5000000]),
                                  rng.random() < .3])
            item = {'steps': steps}
        elif function in ('rest_is_array', 'rest_sanitize_array', 'rest_is_object', 'rest_sanitize_object'):
            value = rv(rng)
            if function.endswith('object') and rng.random() < .25:
                value = hx('')
            item = {'value': value}
        elif function == 'rest_is_ip_address':
            item = {'ip': hx(rng.choice(IPS))}
        elif function == 'rest_parse_hex_color':
            item = {'color': hx(rng.choice(HEX_COLORS))}
        elif function == 'rest_are_values_equal':
            a = rv(rng)
            b = rng.choice([a, a, rv(rng), 1 if a == 1.0 else a, 1.0 if a == 1 else a, 0 if a is False else a])
            item = {'a': a, 'b': b}
        elif function == 'rest_stabilize_value':
            item = {'value': rv(rng)}
        elif function == 'rest_get_best_type_for_value':
            types = rng.sample(ALL_TYPES, rng.choice([1, 2, 3, 4]))
            item = {'value': rv(rng), 'types': [hx(t) for t in types]}
        elif function == 'rest_validate_array_contains_unique_items':
            base = [rv(rng) for _ in range(rng.choice([0, 1, 2, 3, 4]))]
            if base and rng.random() < .5:
                base.append(rng.choice(base))
            item = {'items': {'array': [[i, v] for i, v in enumerate(base)]}}
        elif function == 'rest_get_allowed_schema_keywords':
            item = {}
        elif function == 'rest_default_additional_properties_to_false':
            item = {'schema': schema(rng)}
        elif function == 'rest_validate_json_schema_pattern':
            item = {'pattern': hx(rng.choice(PATTERNS)), 'value': hx(rng.choice(PATTERN_VALUES)) if rng.random() < .93
                    else hx(b'\xff\xfe')}
        elif function == 'rest_find_matching_pattern_property_schema':
            pats = rng.sample(['^a', '^b', 'a#b', '[0-9]+', '^é', '.*'], rng.choice([0, 1, 2, 3]))
            args = [] if rng.random() < .1 else [(hx('patternProperties'), {'array': [[hx(p), {'array': [[hx('type'), hx('string' if i % 2 else 'integer')]]}] for i, p in enumerate(pats)]})]
            item = {'property': hx(rng.choice(['a', 'b', 'ab', 'a#b', '12', 'é', 'zz', ''])), 'args': {'array': args}}
        elif function == 'rest_get_url_prefix':
            item = {'filter': filter_spec(rng, [hx('api'), hx(''), None, hx('wp-json/'), 5])}
        elif function in ('rest_validate_null_value_from_schema', 'rest_validate_boolean_value_from_schema'):
            item = {'value': rv(rng), 'param': hx(rng.choice(['name', 'a[b]', '', 'é', 'x y', '<b>']))}
        elif function in ('rest_validate_value_from_schema', 'rest_sanitize_value_from_schema', 'rest_validate_enum'):
            schema_, value = pick_schema_value(rng)
            if function == 'rest_validate_enum' and not any(p[0]['hex'] == b'enum'.hex() for p in schema_['array']):
                schema_['array'].append([hx('enum'), {'array': [[0, hx('abc')], [1, 5], [2, hx('5')]]}])
            if rng.random() < .1:
                schema_ = {'array': [[hx('type'), hx('string')]] if False else schema_['array']}
            item = {'value': value, 'schema': schema_, 'param': hx(rng.choice(['p', 'param', 'a[b]', '']))}
        elif function.startswith('rest_validate_') and function.endswith('_value_from_schema'):
            kind = function.split('_')[2]
            schema_ = vschema(rng, 0, kind)
            schema_['array'] = [p for p in schema_['array'] if p[0]['hex'] != b'type'.hex()] + [[hx('type'), hx(kind)]]
            item = {'value': vval(rng, kind if rng.random() < .8 else rng.choice(SIMPLE_TYPES)), 'schema': schema_,
                    'param': hx(rng.choice(['p', 'q[0]']))}
        elif function == 'rest_handle_multi_type_schema':
            t = rng.sample(SIMPLE_TYPES + ['bogus', 'weird'], rng.choice([1, 2, 3, 4]))
            item = {'value': vval(rng, rng.choice(SIMPLE_TYPES)),
                    'schema': {'array': [[hx('type'), {'array': [[i, hx(x)] for i, x in enumerate(t)]}]]}, 'param': hx('p')}
        elif function in ('rest_find_any_matching_schema', 'rest_find_one_matching_schema'):
            keyword = 'anyOf' if 'any' in function else 'oneOf'
            item = {'value': vval(rng, rng.choice(['string', 'integer', 'number', 'boolean', 'array'])),
                    'schema': combo_schema(rng, keyword), 'param': hx(rng.choice(['p', 'q']))}
        elif function == 'rest_is_field_included':
            pool = ['a', 'a.b', 'a.b.c', 'b', 'ab', 'a.', '', 'c.d', 'a.bc', 'b.a']
            item = {'field': hx(rng.choice(pool)), 'fields': [hx(x) for x in rng.sample(pool, rng.choice([0, 1, 2, 3]))]}
        elif function == 'rest_get_avatar_sizes':
            item = {'filter': filter_spec(rng, [arr([(0, 16), (1, 32)]), arr([]), None, hx('x')])}
        elif function == 'rest_get_endpoint_args_for_schema':
            props = []
            for name in rng.sample(['id', 'title', 'status', 'meta', 'slug'], rng.choice([0, 1, 2, 3])):
                pairs = [('type', hx(rng.choice(['string', 'integer', 'array'])))]
                if rng.random() < .4:
                    pairs.append(('default', rng.choice([hx('x'), 5, True])))
                if rng.random() < .4:
                    pairs.append(('required', rng.choice([True, False])))
                if rng.random() < .25:
                    pairs.append(('readonly', rng.choice([True, False])))
                if rng.random() < .4:
                    pairs.append(('enum', {'array': [[0, hx('a')], [1, hx('b')]]}))
                if rng.random() < .3:
                    pairs.append(('arg_options', {'array': [[hx(k), v] for k, v in rng.sample(
                        [('required', True), ('default', hx('d')), ('sanitize_callback', hx('absint')), ('type', hx('string'))], rng.choice([1, 2]))]}))
                if rng.random() < .3:
                    pairs.append(('description', hx('d')))
                props.append([hx(name), {'array': [[hx(k), v] for k, v in pairs]}])
            schema_ = {'array': ([[hx('properties'), {'array': props}]] if rng.random() < .9 else [])}
            item = {'schema': schema_, 'method': hx(rng.choice(['POST', 'PUT', 'GET', 'PATCH']))}
        elif function == 'rest_convert_error_to_response':
            entries = []
            for _ in range(rng.choice([1, 1, 2, 3, 4])):
                data = rng.choice([None, hx(''), 0, hx('x'), arr([('status', 404)]), arr([('status', hx('403'))]),
                                   arr([('status', hx('abc'))]), arr([('params', 'p')]), arr([('status', 400), ('extra', 1)])])
                entries.append({'code': hx(rng.choice(['a', 'b', 'rest_x'])), 'message': hx(rng.choice(['m1', 'm2', 'é'])), 'data': data})
            item = {'entries': entries}
        elif function == 'rest_ensure_request':
            item = {'value': rng.choice([hx('/wp/v2/posts'), hx(''), arr([('args', arr([]))]), {'array': []}, arr([('a', 1)])])}
        elif function == 'wp_strip_inline_note_markers':
            item = {'html': hx(note_html(rng))}
        elif function == 'wp_check_widget_editor_deps':
            n = len(out)
            item = {'scripts': [h for i, h in enumerate(['wp-edit-widgets', 'wp-customize-widgets', 'wp-editor']) if n >> i & 1],
                    'styles': ['wp-edit-post'] if n >> 3 & 1 else []}
        elif function == 'check_comment_flood_db':
            item = {'pre': rng.choice([[], [10], [5], [15], [5, 15], [5, 10, 15]]), 'times': rng.choice([0, 1, 2])}
        elif function == 'wp_create_initial_comment_meta':
            item = {'pre': len(out) == 1}
        elif function == 'WP_REST_Request::from_url':
            item = from_url_program(rng)
        elif function.startswith('WP_REST_Request::'):
            item = req_program(rng, function)
        elif function in WIDGET_METHODS:
            item = widget_program(rng, function)
        elif function in WIDGET2_METHODS:
            item = widget2_program(rng, function)
        elif function == 'rest_filter_response_by_context':
            item = filter_context_program(rng)
        elif function in AUTH_METHODS:
            item = auth_program(rng, function)
        elif function in RESP_FUNCS:
            item = resp_program(rng, function)
        elif function == 'register_rest_field':
            item = rest_field_program(rng)
        elif function in ROUTE_METHODS:
            item = route_program(rng, function)
        elif function in RSSW_FUNCS:
            item = rssw_program(rng, function)
        elif function in CM_FUNCS:
            item = cm_program(rng, function)
        elif function in CW_FUNCS:
            item = cw_program(rng, function)
        elif function in CORE_WIDGET_FUNCS:
            item = core_widget_program(rng, function, n)
        elif function in WCQ_FUNCS:
            item = wcq_program(rng, function)
        elif function in RROUTE_FUNCS:
            item = rroute_program(rng, function)
        elif function in WRUNTIME_FUNCS:
            item = wruntime_program(rng, function)
        elif function in WFACTORY_FUNCS:
            item = wfactory_program(rng, function)
        elif function in WIDGET_CLASS_FUNCS:
            item = wclass_program(rng, function)
        elif function in WPC_FUNCS:
            item = wpc_program(rng, function)
        elif function in SERVER_FUNCS:
            item = server_program(rng, function)
        elif function in SERVER2_FUNCS:
            item = server2_program(rng, function)
        elif function in WIDGET3_METHODS:
            item = widget3_program(rng, function)
        elif function in WIDGET4_METHODS or function in WIDGET5_METHODS:
            item = widget4_program(rng, function)
        else:
            raise ValueError(function)
        out.append(item)
    return out
