<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/rest-api.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-request.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-response.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-server.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-widgets-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-widget-types-controller.php';

class Wprs_Note_Widget extends WP_Widget {
    public function __construct() {
        parent::__construct(
            'wprs_note',
            'Note &amp; &#8220;Memo&#8221;',
            [
                'classname' => 'widget_wprs_note',
                'description' => 'Simple &amp; &quot;quoted&quot; note widget.',
                'show_instance_in_rest' => true,
            ]
        );
    }

    public function widget($args, $instance) {
        $title = isset($instance['title']) ? $instance['title'] : '';
        $body  = isset($instance['body']) ? $instance['body'] : '';
        echo $args['before_widget'];
        if ($title !== '') {
            echo $args['before_title'] . esc_html($title) . $args['after_title'];
        }
        echo '<div class="note-body">' . esc_html($body) . '</div>';
        echo $args['after_widget'];
    }

    public function form($instance) {
        $title = isset($instance['title']) ? $instance['title'] : '';
        $body  = isset($instance['body']) ? $instance['body'] : '';
        echo '<p><input id="' . esc_attr($this->get_field_id('title'))
            . '" name="' . esc_attr($this->get_field_name('title'))
            . '" value="' . esc_attr($title) . '"><textarea name="'
            . esc_attr($this->get_field_name('body')) . '">'
            . esc_textarea($body) . '</textarea></p>';
        return 'form_ok';
    }

    public function update($new_instance, $old_instance) {
        $inst = is_array($old_instance) ? $old_instance : [];
        $inst['title'] = isset($new_instance['title']) ? sanitize_text_field($new_instance['title']) : '';
        $inst['body']  = isset($new_instance['body']) ? sanitize_text_field($new_instance['body']) : '';
        return $inst;
    }
}

class Wprs_Legacy_Widget extends WP_Widget {
    public function __construct() {
        parent::__construct(
            'wprs_legacy',
            'Legacy Box',
            [
                'classname' => 'widget_wprs_legacy',
                'description' => 'No raw instance.',
                'show_instance_in_rest' => false,
            ]
        );
    }

    public function widget($args, $instance) {
        $label = isset($instance['label']) ? $instance['label'] : '';
        echo $args['before_widget'] . '<span class="legacy">' . esc_html($label) . '</span>' . $args['after_widget'];
    }

    public function form($instance) {
        $label = isset($instance['label']) ? $instance['label'] : '';
        echo '<p><input id="' . esc_attr($this->get_field_id('label'))
            . '" name="' . esc_attr($this->get_field_name('label'))
            . '" value="' . esc_attr($label) . '"></p>';
        return 'legacy_ok';
    }

    public function update($new_instance, $old_instance) {
        $inst = is_array($old_instance) ? $old_instance : [];
        $inst['label'] = isset($new_instance['label']) ? sanitize_text_field($new_instance['label']) : '';
        return $inst;
    }
}

class Wprs_Class_Marker {}

function wprs_rw_extra_get($obj, $field_name, $request, $object_type) {
    return 'extra:' . $object_type . ':' . ($obj['id'] ?? 'none');
}

function wprs_rw_call_protected($obj, $method, $args = []) {
    $rm = new ReflectionMethod($obj, $method);
    $rm->setAccessible(true);
    return $rm->invokeArgs($obj, $args);
}

function wprs_rw_wire($value) {
    if ($value instanceof WP_Error) {
        return wprs_rw_wire([
            '__wp_error' => [
                'code' => $value->get_error_code(),
                'message' => $value->get_error_message(),
                'data' => $value->get_error_data(),
            ],
        ]);
    }
    if ($value instanceof WP_REST_Response) {
        return wprs_rw_wire([
            '__rest_response' => [
                'data' => $value->get_data(),
                'status' => $value->get_status(),
                'headers' => $value->get_headers(),
                'links' => $value->get_links(),
            ],
        ]);
    }
    if ($value instanceof stdClass) {
        return wprs_rw_wire(['__instance' => 'stdClass']);
    }
    if (is_object($value)) {
        return wprs_rw_wire(['__instance' => get_class($value)]);
    }
    if (is_string($value)) {
        return ['bytes' => bin2hex($value)];
    }
    if (is_float($value)) {
        return ['float' => $value];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $k => $v) {
            $entries[] = [wprs_rw_wire($k), wprs_rw_wire($v)];
        }
        return ['array' => $entries];
    }
    return $value;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$entries = $spec['cases'];

$cases = [];
foreach ($entries as $entry) {
    $in = $entry['input'];
    $saved_filters = $GLOBALS['wp_filter'];
    $saved_sidebars = $GLOBALS['wp_registered_sidebars'] ?? [];
    $saved_widgets = $GLOBALS['wp_registered_widgets'] ?? [];
    $saved_controls = $GLOBALS['wp_registered_widget_controls'] ?? [];
    $saved_updates = $GLOBALS['wp_registered_widget_updates'] ?? [];
    $saved_sidebars_widgets_global = $GLOBALS['sidebars_widgets'] ?? null;
    $saved_sidebars_widgets_cache = $GLOBALS['_wp_sidebars_widgets'] ?? null;
    $saved_sidebars_widgets_opt = get_option('sidebars_widgets', false);
    $saved_factory_widgets = $GLOBALS['wp_widget_factory']->widgets;
    $saved_user_id = get_current_user_id();
    $saved_additional = $GLOBALS['wp_rest_additional_fields'] ?? null;
    $saved_rest_server = $GLOBALS['wp_rest_server'] ?? null;
    $saved_note_opt = get_option('widget_wprs_note', false);
    $saved_legacy_opt = get_option('widget_wprs_legacy', false);

    $GLOBALS['wprs_rw_single_state'] = 'initial-single';
    $GLOBALS['wprs_rw_hook_log'] = [];

    try {
        add_filter('home_url', static function ($url, $path = '') {
            $base = 'https://example.test';
            if ($path !== '' && is_string($path)) {
                return $base . '/' . ltrim($path, '/');
            }
            return $base;
        }, 999, 2);
        add_filter('pre_option_permalink_structure', static fn() => '', 999);
        add_filter('salt', static fn($salt, $scheme) => 'wprs-deterministic-salt-' . $scheme, 999, 2);

        $setup_env = static function () use ($in, $function) {
            $GLOBALS['wprs_rw_single_state'] = 'initial-single';
            $GLOBALS['wp_registered_sidebars'] = [];
            foreach (($in['sidebars'] ?? []) as $sb) {
                $GLOBALS['wp_registered_sidebars'][$sb['id']] = $sb;
            }
            $GLOBALS['wp_registered_widgets'] = [];
            $GLOBALS['wp_registered_widget_controls'] = [];
            $GLOBALS['wp_registered_widget_updates'] = [];
            $GLOBALS['wp_widget_factory']->widgets = [];

            $note_opts = ['_multiwidget' => 1];
            foreach (($in['note_instances'] ?? ['2' => ['title' => 'Hello Note', 'body' => 'Alpha']]) as $num => $inst) {
                $note_opts[(int) $num] = $inst;
            }
            update_option('widget_wprs_note', $note_opts);

            $legacy_opts = ['_multiwidget' => 1];
            foreach (($in['legacy_instances'] ?? ['2' => ['label' => 'Legacy Alpha']]) as $num => $inst) {
                $legacy_opts[(int) $num] = $inst;
            }
            update_option('widget_wprs_legacy', $legacy_opts);

            $GLOBALS['wp_widget_factory']->register('Wprs_Note_Widget');
            $GLOBALS['wp_widget_factory']->register('Wprs_Legacy_Widget');
            $GLOBALS['wp_widget_factory']->_register_widgets();

            // Register a non-WP_Widget single widget with update & control callbacks.
            wp_register_sidebar_widget(
                'wprs_single',
                'Single &apos;Widget&apos;',
                static function ($args) {
                    $bw = $args['before_widget'] ?? '';
                    $aw = $args['after_widget'] ?? '';
                    echo $bw . '<div class="single">' . esc_html($GLOBALS['wprs_rw_single_state']) . '</div>' . $aw;
                },
                [
                    'classname' => ['cls_a', 'cls_b'],
                    'description' => 'Single widget &amp; desc.',
                ]
            );
            wp_register_widget_control(
                'wprs_single',
                'Single',
                static function () {
                    if (!empty($_POST['single_text'])) {
                        $GLOBALS['wprs_rw_single_state'] = sanitize_text_field(wp_unslash($_POST['single_text']));
                    }
                    echo '<input name="single_text" value="' . esc_attr($GLOBALS['wprs_rw_single_state']) . '">';
                }
            );
            $GLOBALS['wp_registered_widget_updates']['wprs_single'] = [
                'callback' => static function () {
                    if (!empty($_POST['delete_widget'])) {
                        $GLOBALS['wprs_rw_single_state'] = 'deleted-single';
                    } elseif (isset($_POST['single_text'])) {
                        $GLOBALS['wprs_rw_single_state'] = sanitize_text_field(wp_unslash($_POST['single_text']));
                    }
                },
                'params' => [[]],
            ];

            // Register a non-WP_Widget widget WITHOUT an update callback.
            wp_register_sidebar_widget(
                'wprs_readonly',
                'Readonly Widget',
                static function () {
                    echo '<span>ro</span>';
                },
                [
                    'classname' => 'ro_cls',
                    'description' => 'Cannot be updated.',
                ]
            );

            if ($function === 'WP_REST_Widget_Types_Controller::encode_form_data') {
                // Also register a widget with an object classname entry to test get_widgets() object branch.
                $GLOBALS['wp_registered_widgets']['wprs_objcls'] = [
                    'id' => 'wprs_objcls',
                    'name' => 'Obj &lt;Cls&gt;',
                    'description' => 'Has object classname.',
                    'callback' => static function () {},
                    'params' => [],
                    'classname' => ['prefix', new Wprs_Class_Marker()],
                ];
            }

            if (isset($in['sidebars_widgets'])) {
                $GLOBALS['sidebars_widgets'] = $in['sidebars_widgets'];
                $GLOBALS['_wp_sidebars_widgets'] = $in['sidebars_widgets'];
                update_option('sidebars_widgets', $in['sidebars_widgets']);
            }
        };

        $out = [];
        $setup_env();
        $GLOBALS['wp_rest_additional_fields'] = [];
        $GLOBALS['wp_rest_server'] = new WP_REST_Server();

        if ($function === 'WP_REST_Widgets_Controller::create_item') {
            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'controller_meta') {
                    $ctrl = new WP_REST_Widgets_Controller();
                    $rm = new ReflectionProperty($ctrl, 'widgets_retrieved');
                    $rm->setAccessible(true);
                    $ab = new ReflectionProperty($ctrl, 'allow_batch');
                    $ab->setAccessible(true);
                    $out[] = [
                        'class' => get_class($ctrl),
                        'widgets_retrieved' => $rm->getValue($ctrl),
                        'allow_batch' => $ab->getValue($ctrl),
                    ];
                } elseif ($m === 'register_routes') {
                    $srv = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $srv;
                    $ctrl = new WP_REST_Widgets_Controller();
                    $ctrl->register_routes();
                    $out[] = $srv->get_routes('wp/v2');
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($m === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[1]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = $ctrl->get_item_schema();
                } elseif ($m === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[1]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = $ctrl->get_public_item_schema();
                } elseif ($m === 'get_collection_params') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = $ctrl->get_collection_params();
                } elseif ($m === 'sanitize_form_data') {
                    $ctrl = new WP_REST_Widgets_Controller();
                    $schema = $ctrl->get_item_schema();
                    $cb = $schema['properties']['form_data']['arg_options']['sanitize_callback'];
                    $out[] = $cb($op[1]);
                } elseif ($m === 'retrieve_widgets_once') {
                    $setup_env();
                    $ctrl = new WP_REST_Widgets_Controller();
                    $rm = new ReflectionProperty($ctrl, 'widgets_retrieved');
                    $rm->setAccessible(true);
                    $before = $rm->getValue($ctrl);
                    wprs_rw_call_protected($ctrl, 'retrieve_widgets');
                    $after1 = $rm->getValue($ctrl);
                    wprs_rw_call_protected($ctrl, 'retrieve_widgets');
                    $after2 = $rm->getValue($ctrl);
                    $out[] = [$before, $after1, $after2];
                } elseif ($m === 'check_read_sidebar_permission') {
                    $setup_env();
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = wprs_rw_call_protected($ctrl, 'check_read_sidebar_permission', [$op[1]]);
                } elseif ($m === 'set_user') {
                    wp_set_current_user($op[1]);
                    $out[] = ['user_id' => get_current_user_id(), 'logged_in' => is_user_logged_in()];
                } elseif ($m === 'permissions_check') {
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = wprs_rw_call_protected($ctrl, 'permissions_check', [new WP_REST_Request('GET', '/wp/v2/widgets')]);
                } elseif ($m === 'create_item_permissions_check') {
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = $ctrl->create_item_permissions_check(new WP_REST_Request('POST', '/wp/v2/widgets'));
                } elseif ($m === 'update_item_permissions_check') {
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = $ctrl->update_item_permissions_check(new WP_REST_Request('PUT', '/wp/v2/widgets/wprs_note-2'));
                } elseif ($m === 'delete_item_permissions_check') {
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = $ctrl->delete_item_permissions_check(new WP_REST_Request('DELETE', '/wp/v2/widgets/wprs_note-2'));
                } elseif ($m === 'get_item_permissions_check') {
                    $setup_env();
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request('GET', '/wp/v2/widgets/' . $op[1]);
                    $req->set_param('id', $op[1]);
                    $out[] = $ctrl->get_item_permissions_check($req);
                } elseif ($m === 'get_items_permissions_check') {
                    $setup_env();
                    if (empty($op[1])) {
                        $GLOBALS['wp_registered_sidebars']['sidebar-pub']['show_in_rest'] = false;
                    }
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request('GET', '/wp/v2/widgets');
                    if ($op[2] !== null) {
                        $req->set_param('sidebar', $op[2]);
                    }
                    $out[] = $ctrl->get_items_permissions_check($req);
                } elseif ($m === 'get_items') {
                    $setup_env();
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/widgets');
                    foreach ($op[2] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_items($req);
                } elseif ($m === 'get_item') {
                    $setup_env();
                    $params = $op[3];
                    $add_extra = !empty($params['add_extra']);
                    unset($params['add_extra']);
                    $GLOBALS['wp_rest_additional_fields'] = $add_extra ? ($in['additional_fields'] ?? []) : [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/widgets/' . $op[2]);
                    $req->set_param('id', $op[2]);
                    foreach ($params as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_item($req);
                } elseif ($m === 'prepare_links') {
                    $ctrl = new WP_REST_Widgets_Controller();
                    $out[] = wprs_rw_call_protected($ctrl, 'prepare_links', [$op[1]]);
                } elseif ($m === 'prepare_item_with_filter') {
                    $setup_env();
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rw_hook_log'] = [];
                    $cb = static function ($response, $widget, $req) {
                        $GLOBALS['wprs_rw_hook_log'][] = $widget['id'] ?? null;
                        $response->header('X-Wprs-Widget', 'filtered');
                        return $response;
                    };
                    add_filter('rest_prepare_widget', $cb, 10, 3);
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/widgets/' . $op[2]);
                    $resp = $ctrl->prepare_item_for_response(['widget_id' => $op[2], 'sidebar_id' => $op[3]], $req);
                    remove_filter('rest_prepare_widget', $cb, 10);
                    $out[] = ['response' => $resp, 'hook_log' => $GLOBALS['wprs_rw_hook_log']];
                } elseif ($m === 'create_item' || $m === 'create_item_signed') {
                    $setup_env();
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rw_hook_log'] = [];
                    $cb = static function ($id, $sidebar_id, $req, $creating) {
                        $GLOBALS['wprs_rw_hook_log'][] = [
                            'id' => $id,
                            'sidebar_id' => $sidebar_id,
                            'creating' => $creating,
                        ];
                    };
                    add_action('rest_after_save_widget', $cb, 10, 4);
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request('POST', '/wp/v2/widgets');
                    if ($m === 'create_item_signed') {
                        $req->set_param('sidebar', $op[1]);
                        $req->set_param('id_base', $op[2]);
                        $ser = serialize($op[3]);
                        $req->set_param('instance', [
                            'encoded' => base64_encode($ser),
                            'hash' => wp_hash($ser),
                        ]);
                    } else {
                        foreach ($op[1] as $k => $v) {
                            $req->set_param($k, $v);
                        }
                    }
                    $resp = $ctrl->create_item($req);
                    remove_action('rest_after_save_widget', $cb, 10);
                    $out[] = [
                        'response' => $resp,
                        'saved_sidebars_widgets' => wp_get_sidebars_widgets(),
                        'hook_log' => $GLOBALS['wprs_rw_hook_log'],
                    ];
                } elseif ($m === 'update_item' || $m === 'update_item_orphan_single') {
                    $setup_env();
                    if ($m === 'update_item_orphan_single') {
                        // Remove wprs_single from all sidebars so sidebar_id is null.
                        $sw = wp_get_sidebars_widgets();
                        $sw['sidebar-pub'] = [];
                        $GLOBALS['sidebars_widgets'] = $sw;
                        $GLOBALS['_wp_sidebars_widgets'] = $sw;
                        update_option('sidebars_widgets', $sw);
                    }
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rw_hook_log'] = [];
                    $cb = static function ($id, $sidebar_id, $req, $creating) {
                        $GLOBALS['wprs_rw_hook_log'][] = [
                            'id' => $id,
                            'sidebar_id' => $sidebar_id,
                            'creating' => $creating,
                        ];
                    };
                    add_action('rest_after_save_widget', $cb, 10, 4);
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request('PUT', '/wp/v2/widgets/' . $op[1]);
                    $req->set_param('id', $op[1]);
                    foreach ($op[2] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $resp = $ctrl->update_item($req);
                    remove_action('rest_after_save_widget', $cb, 10);
                    $out[] = [
                        'response' => $resp,
                        'saved_sidebars_widgets' => wp_get_sidebars_widgets(),
                        'hook_log' => $GLOBALS['wprs_rw_hook_log'],
                    ];
                } elseif ($m === 'delete_item') {
                    $setup_env();
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rw_hook_log'] = [];
                    $cb_del = static function ($widget_id, $sidebar_id, $id_base) {
                        $GLOBALS['wprs_rw_hook_log'][] = [
                            'hook' => 'delete_widget',
                            'widget_id' => $widget_id,
                            'sidebar_id' => $sidebar_id,
                            'id_base' => $id_base,
                        ];
                    };
                    $cb_rest_del = static function ($widget_id, $sidebar_id, $response, $req) {
                        $GLOBALS['wprs_rw_hook_log'][] = [
                            'hook' => 'rest_delete_widget',
                            'widget_id' => $widget_id,
                            'sidebar_id' => $sidebar_id,
                            'status' => ($response instanceof WP_REST_Response) ? $response->get_status() : null,
                        ];
                    };
                    add_action('delete_widget', $cb_del, 10, 3);
                    add_action('rest_delete_widget', $cb_rest_del, 10, 4);
                    $ctrl = new WP_REST_Widgets_Controller();
                    $req = new WP_REST_Request('DELETE', '/wp/v2/widgets/' . $op[1]);
                    $req->set_param('id', $op[1]);
                    if (!empty($op[2])) {
                        $req->set_param('force', true);
                    }
                    $resp = $ctrl->delete_item($req);
                    remove_action('delete_widget', $cb_del, 10);
                    remove_action('rest_delete_widget', $cb_rest_del, 10);
                    $out[] = [
                        'response' => $resp,
                        'saved_sidebars_widgets' => wp_get_sidebars_widgets(),
                        'hook_log' => $GLOBALS['wprs_rw_hook_log'],
                    ];
                }
            }
        } elseif ($function === 'WP_REST_Widget_Types_Controller::encode_form_data') {
            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'controller_meta') {
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $out[] = ['class' => get_class($ctrl)];
                } elseif ($m === 'register_routes') {
                    $srv = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $srv;
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $ctrl->register_routes();
                    $out[] = $srv->get_routes('wp/v2');
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($m === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[1]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $out[] = $ctrl->get_item_schema();
                } elseif ($m === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[1]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $out[] = $ctrl->get_public_item_schema();
                } elseif ($m === 'get_collection_params') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $out[] = $ctrl->get_collection_params();
                } elseif ($m === 'set_user') {
                    wp_set_current_user($op[1]);
                    $out[] = ['user_id' => get_current_user_id(), 'logged_in' => is_user_logged_in()];
                } elseif ($m === 'check_read_permission') {
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $out[] = wprs_rw_call_protected($ctrl, 'check_read_permission');
                } elseif ($m === 'get_items_permissions_check') {
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $out[] = $ctrl->get_items_permissions_check(new WP_REST_Request('GET', '/wp/v2/widget-types'));
                } elseif ($m === 'get_item_permissions_check') {
                    $setup_env();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $req = new WP_REST_Request('GET', '/wp/v2/widget-types/' . $op[1]);
                    $req->set_param('id', $op[1]);
                    $out[] = $ctrl->get_item_permissions_check($req);
                } elseif ($m === 'get_widgets') {
                    $setup_env();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $raw = wprs_rw_call_protected($ctrl, 'get_widgets');
                    // Strip internal params array if closures/non-serializable; compare core fields cleanly.
                    $summary = [];
                    foreach ($raw as $k => $w) {
                        $summary[$k] = [
                            'id' => $w['id'] ?? null,
                            'name' => $w['name'] ?? null,
                            'description' => $w['description'] ?? null,
                            'is_multi' => $w['is_multi'] ?? null,
                            'classname' => $w['classname'] ?? null,
                            'has_callback' => array_key_exists('callback', $w),
                        ];
                    }
                    $out[] = $summary;
                } elseif ($m === 'get_widget') {
                    $setup_env();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $w = $ctrl->get_widget($op[1]);
                    if (is_wp_error($w)) {
                        $out[] = $w;
                    } else {
                        $out[] = [
                            'id' => $w['id'] ?? null,
                            'name' => $w['name'] ?? null,
                            'description' => $w['description'] ?? null,
                            'is_multi' => $w['is_multi'] ?? null,
                            'classname' => $w['classname'] ?? null,
                            'has_callback' => array_key_exists('callback', $w),
                        ];
                    }
                } elseif ($m === 'get_items') {
                    $setup_env();
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/widget-types');
                    foreach ($op[2] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_items($req);
                } elseif ($m === 'get_item') {
                    $setup_env();
                    $params = $op[3];
                    $add_extra = !empty($params['add_extra']);
                    unset($params['add_extra']);
                    $GLOBALS['wp_rest_additional_fields'] = $add_extra ? ($in['additional_fields'] ?? []) : [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/widget-types/' . $op[2]);
                    $req->set_param('id', $op[2]);
                    foreach ($params as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_item($req);
                } elseif ($m === 'prepare_links') {
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $out[] = wprs_rw_call_protected($ctrl, 'prepare_links', [$op[1]]);
                } elseif ($m === 'prepare_item_defaults') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $req = new WP_REST_Request('GET', '/wp/v2/widget-types/' . $op[1]['id']);
                    $out[] = $ctrl->prepare_item_for_response($op[1], $req);
                } elseif ($m === 'prepare_item_with_filter') {
                    $setup_env();
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rw_hook_log'] = [];
                    $cb = static function ($response, $wt, $req) {
                        $GLOBALS['wprs_rw_hook_log'][] = $wt['id'] ?? null;
                        $response->header('X-Wprs-Widget-Type', 'filtered');
                        return $response;
                    };
                    add_filter('rest_prepare_widget_type', $cb, 10, 3);
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/widget-types/' . $op[2]);
                    $wt = $ctrl->get_widget($op[2]);
                    $resp = $ctrl->prepare_item_for_response($wt, $req);
                    remove_filter('rest_prepare_widget_type', $cb, 10);
                    $out[] = ['response' => $resp, 'hook_log' => $GLOBALS['wprs_rw_hook_log']];
                } elseif ($m === 'get_widget_preview') {
                    $setup_env();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $widget_key = $GLOBALS['wp_widget_factory']->get_widget_key($op[1]);
                    $out[] = wprs_rw_call_protected($ctrl, 'get_widget_preview', [$widget_key, $op[2]]);
                } elseif ($m === 'get_widget_form') {
                    $setup_env();
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $wobj = $GLOBALS['wp_widget_factory']->get_widget_object($op[1]);
                    $wobj->_set((int) $op[2]);
                    $mode = $op[4];
                    $GLOBALS['wprs_rw_hook_log'] = [];
                    $cb_form = null;
                    $cb_in = null;
                    if ($mode === 'hooks') {
                        $cb_form = static function ($instance, $widget) {
                            $GLOBALS['wprs_rw_hook_log'][] = ['hook' => 'widget_form_callback', 'id_base' => $widget->id_base];
                            $instance['title'] = ($instance['title'] ?? '') . ' [filtered]';
                            return $instance;
                        };
                        $cb_in = static function (&$widget, &$return, $instance) {
                            $GLOBALS['wprs_rw_hook_log'][] = [
                                'hook' => 'in_widget_form',
                                'id_base' => $widget->id_base,
                                'return' => $return,
                                'title' => $instance['title'] ?? null,
                            ];
                            echo '<div class="extra-form-note">Hooked</div>';
                        };
                        add_filter('widget_form_callback', $cb_form, 10, 2);
                        add_action('in_widget_form', $cb_in, 10, 3);
                    } elseif ($mode === 'false') {
                        $cb_form = static function ($instance, $widget) {
                            $GLOBALS['wprs_rw_hook_log'][] = ['hook' => 'widget_form_callback_false', 'id_base' => $widget->id_base];
                            return false;
                        };
                        $cb_in = static function (&$widget, &$return, $instance) {
                            $GLOBALS['wprs_rw_hook_log'][] = ['hook' => 'in_widget_form_should_not_run'];
                            echo 'SHOULD NOT APPEAR';
                        };
                        add_filter('widget_form_callback', $cb_form, 10, 2);
                        add_action('in_widget_form', $cb_in, 10, 3);
                    }
                    $html = wprs_rw_call_protected($ctrl, 'get_widget_form', [$wobj, $op[3]]);
                    if ($cb_form !== null) {
                        remove_filter('widget_form_callback', $cb_form, 10);
                    }
                    if ($cb_in !== null) {
                        remove_action('in_widget_form', $cb_in, 10);
                    }
                    $out[] = ['html' => $html, 'hook_log' => $GLOBALS['wprs_rw_hook_log']];
                } elseif ($m === 'encode_form_data' || $m === 'encode_form_data_signed') {
                    $setup_env();
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rw_hook_log'] = [];
                    $with_hooks = ($m === 'encode_form_data') ? !empty($op[3]) : !empty($op[5]);
                    $cb_upd = null;
                    $cb_in = null;
                    if ($with_hooks) {
                        $cb_upd = static function ($instance, $new_inst, $old_inst, $widget) {
                            $GLOBALS['wprs_rw_hook_log'][] = [
                                'hook' => 'widget_update_callback',
                                'id_base' => $widget->id_base,
                                'old_title' => $old_inst['title'] ?? null,
                                'new_title' => $new_inst['title'] ?? null,
                            ];
                            $instance['title'] = ($instance['title'] ?? '') . ' [upd]';
                            return $instance;
                        };
                        $cb_in = static function (&$widget, &$return, $instance) {
                            echo '<span class="in-form">OK</span>';
                        };
                        add_filter('widget_update_callback', $cb_upd, 10, 4);
                        add_action('in_widget_form', $cb_in, 10, 3);
                    }
                    $ctrl = new WP_REST_Widget_Types_Controller();
                    $req = new WP_REST_Request('POST', '/wp/v2/widget-types/' . $op[1] . '/encode');
                    $req->set_param('id', $op[1]);
                    if ($m === 'encode_form_data') {
                        foreach ($op[2] as $k => $v) {
                            $req->set_param($k, $v);
                        }
                    } else {
                        $req->set_param('number', $op[2]);
                        $ser = serialize($op[3]);
                        $req->set_param('instance', [
                            'encoded' => base64_encode($ser),
                            'hash' => wp_hash($ser),
                        ]);
                        if ($op[4] !== null) {
                            $req->set_param('form_data', $op[4]);
                        }
                    }
                    $resp = $ctrl->encode_form_data($req);
                    if ($cb_upd !== null) {
                        remove_filter('widget_update_callback', $cb_upd, 10);
                    }
                    if ($cb_in !== null) {
                        remove_action('in_widget_form', $cb_in, 10);
                    }
                    $out[] = ['response' => $resp, 'hook_log' => $GLOBALS['wprs_rw_hook_log']];
                }
            }
        }

        $result = wprs_rw_wire($out);
    } finally {
        $GLOBALS['wp_filter'] = $saved_filters;
        $GLOBALS['wp_registered_sidebars'] = $saved_sidebars;
        $GLOBALS['wp_registered_widgets'] = $saved_widgets;
        $GLOBALS['wp_registered_widget_controls'] = $saved_controls;
        $GLOBALS['wp_registered_widget_updates'] = $saved_updates;
        $GLOBALS['wp_widget_factory']->widgets = $saved_factory_widgets;
        if ($saved_sidebars_widgets_global === null) {
            unset($GLOBALS['sidebars_widgets']);
        } else {
            $GLOBALS['sidebars_widgets'] = $saved_sidebars_widgets_global;
        }
        if ($saved_sidebars_widgets_cache === null) {
            unset($GLOBALS['_wp_sidebars_widgets']);
        } else {
            $GLOBALS['_wp_sidebars_widgets'] = $saved_sidebars_widgets_cache;
        }
        if ($saved_sidebars_widgets_opt !== false) {
            update_option('sidebars_widgets', $saved_sidebars_widgets_opt);
        }
        if ($saved_note_opt !== false) {
            update_option('widget_wprs_note', $saved_note_opt);
        } else {
            delete_option('widget_wprs_note');
        }
        if ($saved_legacy_opt !== false) {
            update_option('widget_wprs_legacy', $saved_legacy_opt);
        } else {
            delete_option('widget_wprs_legacy');
        }
        wp_set_current_user($saved_user_id);
        if ($saved_additional === null) {
            unset($GLOBALS['wp_rest_additional_fields']);
        } else {
            $GLOBALS['wp_rest_additional_fields'] = $saved_additional;
        }
        if ($saved_rest_server === null) {
            unset($GLOBALS['wp_rest_server']);
        } else {
            $GLOBALS['wp_rest_server'] = $saved_rest_server;
        }
    }

    $cases[] = ['id' => $entry['id'], 'input' => $in, 'expected' => $result];
}

$source_map = [
    'WP_REST_Widgets_Controller::create_item' => 'wp-includes/rest-api/endpoints/class-wp-rest-widgets-controller.php',
    'WP_REST_Widget_Types_Controller::encode_form_data' => 'wp-includes/rest-api/endpoints/class-wp-rest-widget-types-controller.php',
];
$source = $source_map[$function];
wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo "wrote " . count($cases) . " cases for $function\n";
