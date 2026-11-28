<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/rest-api.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-request.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-response.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-server.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-run-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-list-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-font-collections-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-icon-collections-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-icons-controller.php';

function wprs_reb2_extra_get($obj, $field_name, $request, $object_type) {
    $id = 'none';
    if (is_array($obj)) {
        if (isset($obj['slug'])) {
            $id = (string) $obj['slug'];
        } elseif (isset($obj['name'])) {
            $id = (string) $obj['name'];
        }
    }
    return 'extra:' . $object_type . ':' . $id;
}

function wprs_reb2_call_method($obj, $method, $args = []) {
    $rm = new ReflectionMethod($obj, $method);
    $rm->setAccessible(true);
    return $rm->invokeArgs($obj, $args);
}

function wprs_reb2_wire($value) {
    if ($value instanceof WP_Error) {
        return wprs_reb2_wire([
            '__wp_error' => [
                'code' => $value->get_error_code(),
                'message' => $value->get_error_message(),
                'data' => $value->get_error_data(),
            ],
        ]);
    }
    if ($value instanceof WP_REST_Response) {
        return wprs_reb2_wire([
            '__rest_response' => [
                'data' => $value->get_data(),
                'status' => $value->get_status(),
                'headers' => $value->get_headers(),
                'links' => $value->get_links(),
            ],
        ]);
    }
    if ($value instanceof stdClass) {
        return wprs_reb2_wire(['__instance' => 'stdClass']);
    }
    if (is_object($value)) {
        return wprs_reb2_wire(['__instance' => get_class($value)]);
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
            $entries[] = [wprs_reb2_wire($k), wprs_reb2_wire($v)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_reb2_build_ability(array $spec): WP_Ability {
    $perm_mode = $spec['perm_mode'] ?? 'allow';
    $exec_mode = $spec['exec_mode'] ?? 'fixed_ok';

    $perm_cb = static function ($input = null) use ($perm_mode) {
        if ($perm_mode === 'deny_bool') {
            return false;
        }
        if ($perm_mode === 'deny_error') {
            return new WP_Error('custom_perm_denied', 'Custom permission denied.');
        }
        return true;
    };

    $exec_cb = static function ($input = null) use ($exec_mode, $spec) {
        if ($exec_mode === 'error') {
            return new WP_Error('custom_exec_failed', 'Execution failed.', ['status' => 500]);
        }
        if ($exec_mode === 'echo') {
            return [
                'ability' => $spec['name'],
                'received' => $input,
            ];
        }
        return ['ok' => true];
    };

    $args = [
        'label' => $spec['label'],
        'description' => $spec['description'],
        'category' => $spec['category'],
        'execute_callback' => $exec_cb,
        'permission_callback' => $perm_cb,
        'input_schema' => $spec['input_schema'] ?? [],
        'output_schema' => $spec['output_schema'] ?? [],
        'meta' => $spec['meta'] ?? [],
    ];
    return new WP_Ability($spec['name'], $args);
}

function wprs_reb2_build_font_collection(array $spec): WP_Font_Collection {
    if (isset($spec['error'])) {
        $fc = new WP_Font_Collection($spec['slug'], ['name' => 'Tmp', 'font_families' => [['slug' => 'a']]]);
        $rp = new ReflectionProperty($fc, 'data');
        $rp->setAccessible(true);
        $rp->setValue($fc, new WP_Error($spec['error']['code'], $spec['error']['message']));
        return $fc;
    }
    $fc = new WP_Font_Collection($spec['slug'], ['name' => $spec['name'], 'font_families' => [['slug' => 'tmp']]]);
    $rp = new ReflectionProperty($fc, 'data');
    $rp->setAccessible(true);
    $rp->setValue($fc, [
        'name' => $spec['name'],
        'description' => $spec['description'] ?? '',
        'font_families' => $spec['font_families'] ?? [],
        'categories' => $spec['categories'] ?? [],
    ]);
    return $fc;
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
    $saved_user_id = get_current_user_id();
    $saved_additional = $GLOBALS['wp_rest_additional_fields'] ?? null;
    $saved_rest_server = $GLOBALS['wp_rest_server'] ?? null;

    // Save registries via reflection.
    $ab_reg = WP_Abilities_Registry::get_instance();
    $ab_rp = new ReflectionProperty($ab_reg, 'registered_abilities');
    $ab_rp->setAccessible(true);
    $saved_abilities = $ab_rp->getValue($ab_reg);

    $font_lib = WP_Font_Library::get_instance();
    $font_rp = new ReflectionProperty($font_lib, 'collections');
    $font_rp->setAccessible(true);
    $saved_fonts = $font_rp->getValue($font_lib);

    $icon_col_reg = WP_Icon_Collections_Registry::get_instance();
    $icon_col_rp = new ReflectionProperty($icon_col_reg, 'registered_collections');
    $icon_col_rp->setAccessible(true);
    $saved_icon_cols = $icon_col_rp->getValue($icon_col_reg);

    $icons_reg = WP_Icons_Registry::get_instance();
    $icons_rp = new ReflectionProperty($icons_reg, 'registered_icons');
    $icons_rp->setAccessible(true);
    $saved_icons = $icons_rp->getValue($icons_reg);

    try {
        add_filter('home_url', static function ($url, $path = '') {
            $base = 'https://example.test';
            if ($path !== '' && is_string($path)) {
                return $base . '/' . ltrim($path, '/');
            }
            return $base;
        }, 99, 2);
        add_filter('pre_option_permalink_structure', static function () {
            return '';
        }, 99);

        $GLOBALS['wp_rest_additional_fields'] = [];
        $GLOBALS['wp_rest_server'] = new WP_REST_Server();
        $additional_cfg = $in['additional_fields'] ?? [];
        $results = [];

        if ($function === 'WP_REST_Abilities_V1_Run_Controller::execute_ability') {
            $map = [];
            foreach ($in['abilities'] ?? [] as $ab_spec) {
                $map[$ab_spec['name']] = wprs_reb2_build_ability($ab_spec);
            }
            $ab_rp->setValue($ab_reg, $map);

            $ctrl = new WP_REST_Abilities_V1_Run_Controller();
            foreach ($in['ops'] as $op) {
                $kind = $op[0];
                if ($kind === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                    $results[] = ['set_user' => (int) $op[1]];
                } elseif ($kind === 'register_routes') {
                    $server = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $server;
                    $ctrl->register_routes();
                    $results[] = $server->get_routes();
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($kind === 'get_run_args') {
                    $results[] = $ctrl->get_run_args();
                } elseif ($kind === 'get_run_schema') {
                    $results[] = $ctrl->get_run_schema();
                } elseif ($kind === 'validate_request_method') {
                    $results[] = $ctrl->validate_request_method((string) $op[1], $op[2]);
                } elseif ($kind === 'ensure_error_status') {
                    $mode = $op[1];
                    $status = (int) $op[2];
                    if ($mode === 'no_data') {
                        $err = new WP_Error('test_err', 'Test error');
                    } elseif ($mode === 'array_without_status') {
                        $err = new WP_Error('test_err', 'Test error', ['detail' => 'x']);
                    } else {
                        $err = new WP_Error('test_err', 'Test error', ['status' => 422]);
                    }
                    $results[] = wprs_reb2_call_method($ctrl, 'ensure_error_status', [$err, $status]);
                } elseif ($kind === 'input_contains_error') {
                    $mode = $op[1];
                    if ($mode === 'scalar') {
                        $val = 'hello';
                    } elseif ($mode === 'flat_array') {
                        $val = [1, 'two', ['three']];
                    } elseif ($mode === 'direct_error') {
                        $val = new WP_Error('e', 'Direct');
                    } else {
                        $val = ['outer' => ['inner' => new WP_Error('e', 'Nested')]];
                    }
                    $results[] = wprs_reb2_call_method($ctrl, 'input_contains_error', [$val]);
                } elseif ($kind === 'get_input_from_request') {
                    $req = new WP_REST_Request($op[1], '/wp-abilities/v1/abilities/demo/read-echo/run');
                    if (is_array($op[2])) {
                        $req->set_query_params($op[2]);
                    }
                    if (is_array($op[3])) {
                        $req->set_header('Content-Type', 'application/json');
                        $req->set_body(wp_json_encode($op[3]));
                    }
                    $results[] = wprs_reb2_call_method($ctrl, 'get_input_from_request', [$req]);
                } elseif ($kind === 'sanitize_input_for_ability') {
                    $req = new WP_REST_Request('GET', '/wp-abilities/v1/abilities/' . $op[1] . '/run');
                    $req->set_url_params(['name' => $op[1]]);
                    $results[] = $ctrl->sanitize_input_for_ability($op[2], $req);
                } elseif ($kind === 'coerce_input_to_schema') {
                    $ab = wp_get_ability($op[1]);
                    $results[] = wprs_reb2_call_method($ctrl, 'coerce_input_to_schema', [$op[2], $ab]);
                } elseif ($kind === 'check_ability_permissions') {
                    $req = new WP_REST_Request($op[1], '/wp-abilities/v1/abilities/' . $op[2] . '/run');
                    $req->set_url_params(['name' => $op[2]]);
                    if (is_array($op[3]) && !empty($op[3])) {
                        $req->set_query_params($op[3]);
                    }
                    if (is_array($op[4])) {
                        $req->set_header('Content-Type', 'application/json');
                        $req->set_body(wp_json_encode($op[4]));
                    }
                    $results[] = $ctrl->check_ability_permissions($req);
                } elseif ($kind === 'check_ability_permissions_norm_err') {
                    $mode = $op[3];
                    $cb = static function () use ($mode) {
                        if ($mode === 'with_status_422') {
                            return new WP_Error('norm_failed', 'Bad normalized input.', ['status' => 422]);
                        }
                        return new WP_Error('norm_failed', 'Bad normalized input.');
                    };
                    add_filter('wp_ability_normalize_input', $cb, 10, 1);
                    $req = new WP_REST_Request($op[1], '/wp-abilities/v1/abilities/' . $op[2] . '/run');
                    $req->set_url_params(['name' => $op[2]]);
                    $res = $ctrl->check_ability_permissions($req);
                    remove_filter('wp_ability_normalize_input', $cb, 10);
                    $results[] = $res;
                } elseif ($kind === 'execute_ability') {
                    $req = new WP_REST_Request($op[1], '/wp-abilities/v1/abilities/' . $op[2] . '/run');
                    $req->set_url_params(['name' => $op[2]]);
                    if (is_array($op[3]) && !empty($op[3])) {
                        $req->set_query_params($op[3]);
                    }
                    if (is_array($op[4])) {
                        $req->set_header('Content-Type', 'application/json');
                        $req->set_body(wp_json_encode($op[4]));
                    }
                    $results[] = $ctrl->execute_ability($req);
                }
            }
        } elseif ($function === 'WP_REST_Abilities_V1_List_Controller::get_items') {
            $map = [];
            foreach ($in['abilities'] ?? [] as $ab_spec) {
                $map[$ab_spec['name']] = wprs_reb2_build_ability($ab_spec);
            }
            $ab_rp->setValue($ab_reg, $map);

            $ctrl = new WP_REST_Abilities_V1_List_Controller();
            foreach ($in['ops'] as $op) {
                $kind = $op[0];
                if ($kind === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                    $results[] = ['set_user' => (int) $op[1]];
                } elseif ($kind === 'register_routes') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $server = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $server;
                    $ctrl->register_routes();
                    $results[] = $server->get_routes();
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($kind === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_item_schema();
                } elseif ($kind === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_public_item_schema();
                } elseif ($kind === 'get_collection_params') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    if ($op[1]) {
                        $cb = static function ($params) {
                            $params['custom_filter'] = ['type' => 'string', 'description' => 'Added by hook.'];
                            return $params;
                        };
                        add_filter('rest_abilities_collection_params', $cb, 10, 1);
                        $res = $ctrl->get_collection_params();
                        remove_filter('rest_abilities_collection_params', $cb, 10);
                        $results[] = $res;
                    } else {
                        $results[] = $ctrl->get_collection_params();
                    }
                } elseif ($kind === 'get_items_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp-abilities/v1/abilities');
                    $results[] = $ctrl->get_items_permissions_check($req);
                } elseif ($kind === 'get_item_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp-abilities/v1/abilities/alpha/first');
                    $results[] = $ctrl->get_item_permissions_check($req);
                } elseif ($kind === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request($op[1], '/wp-abilities/v1/abilities');
                    $req->set_query_params($op[2]);
                    $results[] = $ctrl->get_items($req);
                } elseif ($kind === 'get_item') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp-abilities/v1/abilities/' . $op[1]);
                    $req->set_url_params(['name' => $op[1]]);
                    if (!empty($op[2])) {
                        $req->set_query_params($op[2]);
                    }
                    $results[] = $ctrl->get_item($req);
                } elseif ($kind === 'prepare_item_for_response') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp-abilities/v1/abilities/' . $op[1]);
                    $req->set_query_params($op[2]);
                    $ab = wp_get_ability($op[1]);
                    $results[] = $ctrl->prepare_item_for_response($ab, $req);
                }
            }
        } elseif ($function === 'WP_REST_Font_Collections_Controller::get_items') {
            $cols = [];
            foreach ($in['collections'] ?? [] as $c_spec) {
                $fc = wprs_reb2_build_font_collection($c_spec);
                $cols[$fc->slug] = $fc;
            }
            $font_rp->setValue($font_lib, $cols);

            $ctrl = new WP_REST_Font_Collections_Controller();
            foreach ($in['ops'] as $op) {
                $kind = $op[0];
                if ($kind === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                    $results[] = ['set_user' => (int) $op[1]];
                } elseif ($kind === 'register_routes') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $server = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $server;
                    $ctrl->register_routes();
                    $results[] = $server->get_routes();
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($kind === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_item_schema();
                } elseif ($kind === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_public_item_schema();
                } elseif ($kind === 'get_collection_params') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    if ($op[1]) {
                        $cb = static function ($params) {
                            $params['custom_fc'] = ['type' => 'boolean', 'default' => false];
                            return $params;
                        };
                        add_filter('rest_font_collections_collection_params', $cb, 10, 1);
                        $res = $ctrl->get_collection_params();
                        remove_filter('rest_font_collections_collection_params', $cb, 10);
                        $results[] = $res;
                    } else {
                        $results[] = $ctrl->get_collection_params();
                    }
                } elseif ($kind === 'get_items_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp/v2/font-collections');
                    $results[] = $ctrl->get_items_permissions_check($req);
                } elseif ($kind === 'prepare_links') {
                    $fc = $cols[$op[1]];
                    $results[] = wprs_reb2_call_method($ctrl, 'prepare_links', [$fc]);
                } elseif ($kind === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request($op[1], '/wp/v2/font-collections');
                    $req->set_query_params($op[2]);
                    if ($op[4]) {
                        $cb = static function ($response, $item) {
                            $response->header('X-Wprs-Font-Hook', $item->slug);
                            return $response;
                        };
                        add_filter('rest_prepare_font_collection', $cb, 10, 2);
                        $res = $ctrl->get_items($req);
                        remove_filter('rest_prepare_font_collection', $cb, 10);
                        $results[] = $res;
                    } else {
                        $results[] = $ctrl->get_items($req);
                    }
                } elseif ($kind === 'get_item') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[4] ? $additional_cfg : [];
                    $req = new WP_REST_Request($op[1], '/wp/v2/font-collections/' . $op[2]);
                    $req->set_url_params(['slug' => $op[2]]);
                    if (!empty($op[3])) {
                        $req->set_query_params($op[3]);
                    }
                    if ($op[5]) {
                        $cb = static function ($response, $item) {
                            $response->header('X-Wprs-Font-Hook', $item->slug);
                            return $response;
                        };
                        add_filter('rest_prepare_font_collection', $cb, 10, 2);
                        $res = $ctrl->get_item($req);
                        remove_filter('rest_prepare_font_collection', $cb, 10);
                        $results[] = $res;
                    } else {
                        $results[] = $ctrl->get_item($req);
                    }
                } elseif ($kind === 'get_items_empty') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $font_rp->setValue($font_lib, []);
                    $req = new WP_REST_Request($op[1], '/wp/v2/font-collections');
                    $req->set_query_params($op[2]);
                    $results[] = $ctrl->get_items($req);
                    $font_rp->setValue($font_lib, $cols);
                }
            }
        } elseif ($function === 'WP_REST_Icon_Collections_Controller::get_items') {
            $cols = [];
            foreach ($in['icon_collections'] ?? [] as $c) {
                $cols[$c['slug']] = $c;
            }
            $icon_col_rp->setValue($icon_col_reg, $cols);

            $ctrl = new WP_REST_Icon_Collections_Controller();
            foreach ($in['ops'] as $op) {
                $kind = $op[0];
                if ($kind === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                    $results[] = ['set_user' => (int) $op[1]];
                } elseif ($kind === 'register_routes') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $server = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $server;
                    $ctrl->register_routes();
                    $results[] = $server->get_routes();
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($kind === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_item_schema();
                } elseif ($kind === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_public_item_schema();
                } elseif ($kind === 'get_collection_params') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $results[] = $ctrl->get_collection_params();
                } elseif ($kind === 'get_items_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp/v2/icon-collections');
                    $results[] = $ctrl->get_items_permissions_check($req);
                } elseif ($kind === 'get_item_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp/v2/icon-collections/core');
                    $results[] = $ctrl->get_item_permissions_check($req);
                } elseif ($kind === 'get_icon_collection') {
                    $results[] = $ctrl->get_icon_collection($op[1]);
                } elseif ($kind === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[2] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp/v2/icon-collections');
                    if (!empty($op[1])) {
                        $req->set_query_params($op[1]);
                    }
                    $results[] = $ctrl->get_items($req);
                } elseif ($kind === 'get_item') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp/v2/icon-collections/' . $op[1]);
                    $req->set_url_params(['slug' => $op[1]]);
                    if (!empty($op[2])) {
                        $req->set_query_params($op[2]);
                    }
                    $results[] = $ctrl->get_item($req);
                } elseif ($kind === 'prepare_item_for_response') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp/v2/icon-collections');
                    if (!empty($op[2])) {
                        $req->set_query_params($op[2]);
                    }
                    $results[] = $ctrl->prepare_item_for_response($op[1], $req);
                }
            }
        } elseif ($function === 'WP_REST_Icons_Controller::get_icon') {
            $cols = [];
            foreach ($in['icon_collections'] ?? [] as $c) {
                $cols[$c['slug']] = $c;
            }
            $icon_col_rp->setValue($icon_col_reg, $cols);

            $icons = [];
            foreach ($in['icons'] ?? [] as $ic) {
                $icons[$ic['name']] = $ic;
            }
            $icons_rp->setValue($icons_reg, $icons);

            $ctrl = new WP_REST_Icons_Controller();
            foreach ($in['ops'] as $op) {
                $kind = $op[0];
                if ($kind === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                    $results[] = ['set_user' => (int) $op[1]];
                } elseif ($kind === 'register_routes') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $server = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $server;
                    $ctrl->register_routes();
                    $results[] = $server->get_routes();
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($kind === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_item_schema();
                } elseif ($kind === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $additional_cfg : [];
                    $results[] = $ctrl->get_public_item_schema();
                } elseif ($kind === 'get_collection_params') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $results[] = $ctrl->get_collection_params();
                } elseif ($kind === 'get_items_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp/v2/icons');
                    $results[] = $ctrl->get_items_permissions_check($req);
                } elseif ($kind === 'get_item_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp/v2/icons/core/arrow-left');
                    $results[] = $ctrl->get_item_permissions_check($req);
                } elseif ($kind === 'get_icon') {
                    $results[] = $ctrl->get_icon($op[1]);
                } elseif ($kind === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[2] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp/v2/icons');
                    if (!empty($op[1])) {
                        $req->set_query_params($op[1]);
                    }
                    $results[] = $ctrl->get_items($req);
                } elseif ($kind === 'get_item') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp/v2/icons/' . $op[1]);
                    $req->set_url_params(['name' => $op[1]]);
                    if (!empty($op[2])) {
                        $req->set_query_params($op[2]);
                    }
                    $results[] = $ctrl->get_item($req);
                } elseif ($kind === 'prepare_item_for_response') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[3] ? $additional_cfg : [];
                    $req = new WP_REST_Request('GET', '/wp/v2/icons');
                    if (!empty($op[2])) {
                        $req->set_query_params($op[2]);
                    }
                    $results[] = $ctrl->prepare_item_for_response($op[1], $req);
                }
            }
        }

        $cases[] = [
            'id' => $entry['id'],
            'input' => $in,
            'expected' => wprs_reb2_wire($results),
        ];
    } finally {
        $ab_rp->setValue($ab_reg, $saved_abilities);
        $font_rp->setValue($font_lib, $saved_fonts);
        $icon_col_rp->setValue($icon_col_reg, $saved_icon_cols);
        $icons_rp->setValue($icons_reg, $saved_icons);
        $GLOBALS['wp_filter'] = $saved_filters;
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
}

$source_map = [
    'WP_REST_Abilities_V1_Run_Controller::execute_ability' => 'wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-run-controller.php',
    'WP_REST_Abilities_V1_List_Controller::get_items' => 'wp-includes/rest-api/endpoints/class-wp-rest-abilities-v1-list-controller.php',
    'WP_REST_Font_Collections_Controller::get_items' => 'wp-includes/rest-api/endpoints/class-wp-rest-font-collections-controller.php',
    'WP_REST_Icon_Collections_Controller::get_items' => 'wp-includes/rest-api/endpoints/class-wp-rest-icon-collections-controller.php',
    'WP_REST_Icons_Controller::get_icon' => 'wp-includes/rest-api/endpoints/class-wp-rest-icons-controller.php',
];
$source = $source_map[$function];
wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo "wrote " . count($cases) . " cases for $function\n";
