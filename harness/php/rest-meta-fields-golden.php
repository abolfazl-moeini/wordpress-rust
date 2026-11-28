<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/rest-api.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-request.php';
require_once ABSPATH . 'wp-includes/rest-api/fields/class-wp-rest-meta-fields.php';
require_once ABSPATH . 'wp-includes/rest-api/fields/class-wp-rest-comment-meta-fields.php';
require_once ABSPATH . 'wp-includes/rest-api/fields/class-wp-rest-post-meta-fields.php';
require_once ABSPATH . 'wp-includes/rest-api/fields/class-wp-rest-term-meta-fields.php';
require_once ABSPATH . 'wp-includes/rest-api/fields/class-wp-rest-user-meta-fields.php';

class Wprs_Custom_REST_Meta_Fields extends WP_REST_Meta_Fields {
    private $meta_type;
    private $rest_field_type;

    public function __construct($meta_type, $rest_field_type) {
        $this->meta_type = $meta_type;
        $this->rest_field_type = $rest_field_type;
    }

    protected function get_meta_type() {
        return $this->meta_type;
    }

    protected function get_rest_field_type() {
        return $this->rest_field_type;
    }
}

function wprs_rmf_upper_prepare($value, $request, $args) {
    return 'UPPER:' . strtoupper((string) $value);
}

function wprs_rmf_make($kind, $arg1 = null, $arg2 = null) {
    if ($kind === 'comment') {
        return new WP_REST_Comment_Meta_Fields();
    }
    if ($kind === 'post') {
        return new WP_REST_Post_Meta_Fields((string) $arg1);
    }
    if ($kind === 'term') {
        return new WP_REST_Term_Meta_Fields((string) $arg1);
    }
    if ($kind === 'user') {
        return new WP_REST_User_Meta_Fields();
    }
    return new Wprs_Custom_REST_Meta_Fields((string) $arg1, (string) $arg2);
}

function wprs_rmf_call_protected($obj, $method, $args = []) {
    $rm = new ReflectionMethod($obj, $method);
    $rm->setAccessible(true);
    return $rm->invokeArgs($obj, $args);
}

function wprs_rmf_wire($value) {
    if ($value instanceof WP_Error) {
        $errors = [];
        $error_data = [];
        $all_error_data = [];
        foreach ($value->get_error_codes() as $code) {
            $errors[$code] = $value->get_error_messages($code);
            $d = $value->get_error_data($code);
            if ($d !== null) {
                $error_data[$code] = $d;
            }
            $all = $value->get_all_error_data($code);
            if (!empty($all)) {
                $all_error_data[$code] = $all;
            }
        }
        return wprs_rmf_wire([
            '__wp_error' => [
                'errors' => $errors,
                'error_data' => $error_data,
                'all_error_data' => $all_error_data,
            ],
        ]);
    }
    if ($value instanceof WP_REST_Meta_Fields) {
        return wprs_rmf_wire(['__instance' => get_class($value)]);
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
            $entries[] = [wprs_rmf_wire($k), wprs_rmf_wire($v)];
        }
        return ['array' => $entries];
    }
    return $value;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$cases = [];

foreach ($spec['cases'] as $entry) {
    $in = $entry['input'];
    $saved_meta_keys = $GLOBALS['wp_meta_keys'] ?? null;
    $saved_additional = $GLOBALS['wp_rest_additional_fields'] ?? null;
    $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
    $saved_user_id = get_current_user_id();

    $GLOBALS['wp_meta_keys'] = [];
    $GLOBALS['wp_rest_additional_fields'] = [];

    $touched_meta = [];
    $dep_log = [];

    add_filter('deprecated_function_trigger_error', '__return_false', 9999);
    add_action('deprecated_function_run', static function ($fn, $repl, $ver) use (&$dep_log) {
        $dep_log[] = [$fn, $repl, $ver];
    }, 10, 3);

    try {
        foreach ($in['registrations'] ?? [] as $reg) {
            register_meta($reg[0], $reg[1], $reg[2]);
            $touched_meta[] = [$reg[0], 1, $reg[1]];
        }
        foreach ($in['initial_meta'] ?? [] as $row) {
            delete_metadata($row[0], $row[1], $row[2]);
        }
        foreach ($in['initial_meta'] ?? [] as $row) {
            add_metadata($row[0], $row[1], $row[2], $row[3]);
            $touched_meta[] = [$row[0], $row[1], $row[2]];
        }

        $req = new WP_REST_Request('GET', '/wp/v2/test');
        $out = [];

        foreach ($in['ops'] as $op) {
            $m = $op[0];
            if ($m === 'subclass_info') {
                $obj = wprs_rmf_make($op[1], $op[2], $op[3]);
                $out[] = [
                    'class' => get_class($obj),
                    'meta_type' => wprs_rmf_call_protected($obj, 'get_meta_type'),
                    'meta_subtype' => wprs_rmf_call_protected($obj, 'get_meta_subtype'),
                    'rest_field_type' => wprs_rmf_call_protected($obj, 'get_rest_field_type'),
                ];
            } elseif ($m === 'get_empty_value_for_type') {
                $obj = new WP_REST_Comment_Meta_Fields();
                $out[] = wprs_rmf_call_protected($obj, 'get_empty_value_for_type', [$op[1]]);
            } elseif ($m === 'check_meta_is_array') {
                $obj = new WP_REST_Comment_Meta_Fields();
                $out[] = $obj->check_meta_is_array($op[1], $req, 'meta');
            } elseif ($m === 'default_additional_properties_to_false') {
                $dep_log = [];
                $obj = new WP_REST_Comment_Meta_Fields();
                $res = wprs_rmf_call_protected($obj, 'default_additional_properties_to_false', [$op[1]]);
                $out[] = ['schema' => $res, 'deprecated' => $dep_log];
            } elseif ($m === 'get_registered_fields') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = wprs_rmf_call_protected($obj, 'get_registered_fields');
            } elseif ($m === 'get_field_schema') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = $obj->get_field_schema();
            } elseif ($m === 'register_field') {
                $dep_log = [];
                $GLOBALS['wp_rest_additional_fields'] = [];
                $obj = wprs_rmf_make($op[1], $op[2]);
                $obj->register_field();
                $out[] = [
                    'fields' => $GLOBALS['wp_rest_additional_fields'],
                    'deprecated' => $dep_log,
                ];
            } elseif ($m === 'prepare_value') {
                $out[] = WP_REST_Meta_Fields::prepare_value($op[1], $req, $op[2]);
            } elseif ($m === 'prepare_value_for_response') {
                $obj = new WP_REST_Post_Meta_Fields('post');
                $args_arg = $op[2];
                if (($args_arg['prepare_callback'] ?? null) === '__default__') {
                    $args_arg['prepare_callback'] = [$obj, 'prepare_value'];
                }
                $out[] = wprs_rmf_call_protected($obj, 'prepare_value_for_response', [$op[1], $req, $args_arg]);
            } elseif ($m === 'get_value') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = $obj->get_value($op[3], $req);
            } elseif ($m === 'set_user') {
                wp_set_current_user($op[1]);
                $out[] = ['user_id' => get_current_user_id(), 'logged_in' => is_user_logged_in()];
            } elseif ($m === 'is_same') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = wprs_rmf_call_protected($obj, 'is_meta_value_same_as_stored_value', [$op[3], $op[4], $op[5], $op[6]]);
            } elseif ($m === 'update_meta_value') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = wprs_rmf_call_protected($obj, 'update_meta_value', [$op[3], $op[4], $op[5], $op[6]]);
            } elseif ($m === 'update_multi_meta_value') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = wprs_rmf_call_protected($obj, 'update_multi_meta_value', [$op[3], $op[4], $op[5], $op[6]]);
            } elseif ($m === 'delete_meta_value') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = wprs_rmf_call_protected($obj, 'delete_meta_value', [$op[3], $op[4], $op[5]]);
            } elseif ($m === 'update_value') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $out[] = $obj->update_value($op[4], $op[3]);
            } elseif ($m === 'update_meta_value_db_fail') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $hook = 'update_' . wprs_rmf_call_protected($obj, 'get_meta_type') . '_metadata';
                add_filter($hook, '__return_false', 999);
                $res = wprs_rmf_call_protected($obj, 'update_meta_value', [$op[3], $op[4], $op[5], $op[6]]);
                remove_filter($hook, '__return_false', 999);
                $out[] = $res;
            } elseif ($m === 'delete_meta_value_db_fail') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $hook = 'delete_' . wprs_rmf_call_protected($obj, 'get_meta_type') . '_metadata';
                add_filter($hook, '__return_false', 999);
                $res = wprs_rmf_call_protected($obj, 'delete_meta_value', [$op[3], $op[4], $op[5]]);
                remove_filter($hook, '__return_false', 999);
                $out[] = $res;
            } elseif ($m === 'update_multi_add_db_fail') {
                $obj = wprs_rmf_make($op[1], $op[2]);
                $hook = 'add_' . wprs_rmf_call_protected($obj, 'get_meta_type') . '_metadata';
                add_filter($hook, '__return_false', 999);
                $res = wprs_rmf_call_protected($obj, 'update_multi_meta_value', [$op[3], $op[4], $op[5], $op[6]]);
                remove_filter($hook, '__return_false', 999);
                $out[] = $res;
            }
        }

        $result = wprs_rmf_wire($out);
    } finally {
        $GLOBALS['wp_filter'] = $saved_filters;
        foreach ($touched_meta as $t) {
            delete_metadata($t[0], $t[1], $t[2]);
        }
        wp_set_current_user($saved_user_id);
        if ($saved_meta_keys === null) {
            unset($GLOBALS['wp_meta_keys']);
        } else {
            $GLOBALS['wp_meta_keys'] = $saved_meta_keys;
        }
        if ($saved_additional === null) {
            unset($GLOBALS['wp_rest_additional_fields']);
        } else {
            $GLOBALS['wp_rest_additional_fields'] = $saved_additional;
        }
    }

    $cases[] = ['id' => $entry['id'], 'input' => $in, 'expected' => $result];
}

$source = 'wp-includes/rest-api/fields/class-wp-rest-meta-fields.php';
wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo "wrote " . count($cases) . " cases for $function\n";
