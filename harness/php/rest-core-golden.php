<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/rest-api.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-request.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-response.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-server.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php';

function wprs_rc_wire($value) {
    if ($value instanceof WP_Error) {
        return wprs_rc_wire([
            '__wp_error' => [
                'code' => $value->get_error_code(),
                'message' => $value->get_error_message(),
                'data' => $value->get_error_data(),
            ],
        ]);
    }
    if ($value instanceof WP_REST_Response) {
        return wprs_rc_wire([
            '__rest_response' => [
                'data' => $value->get_data(),
                'status' => $value->get_status(),
                'headers' => $value->get_headers(),
            ],
        ]);
    }
    if (is_string($value)) {
        return ['bytes' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $k => $v) {
            $entries[] = [wprs_rc_wire($k), wprs_rc_wire($v)];
        }
        return ['array' => $entries];
    }
    return $value;
}

class Wprs_Test_REST_Controller extends WP_REST_Controller {
    public $test_base_schema = [];

    public function get_item_schema() {
        if (!empty($this->test_base_schema)) {
            return $this->add_additional_fields_schema($this->test_base_schema);
        }
        return parent::get_item_schema();
    }

    public function call_protected($method, $args = []) {
        return $this->$method(...$args);
    }
}

class Wprs_Test_REST_Server extends WP_REST_Server {
    public function call_protected($method, $args = []) {
        return $this->$method(...$args);
    }
}

$wprs_rc_cb_log = [];

function wprs_rc_get_field($obj, $field_name, $request, $object_type) {
    global $wprs_rc_cb_log;
    $wprs_rc_cb_log[] = ['get', $field_name, $object_type, $obj['id'] ?? null];
    return 'val:' . $field_name . ':' . ($obj['id'] ?? 'none');
}

function wprs_rc_update_ok($value, $obj, $field_name, $request, $object_type) {
    global $wprs_rc_cb_log;
    $wprs_rc_cb_log[] = ['update_ok', $field_name, $object_type, $value];
    return true;
}

function wprs_rc_update_err($value, $obj, $field_name, $request, $object_type) {
    global $wprs_rc_cb_log;
    $wprs_rc_cb_log[] = ['update_err', $field_name, $object_type, $value];
    return new WP_Error('update_failed', 'Could not update ' . $field_name, ['status' => 400]);
}

function wprs_run_cgi_headers(array $case, string $mode) {
    $php_cgi = trim((string) shell_exec('which php-cgi'));
    if ($php_cgi === '') {
        throw new RuntimeException('php-cgi not found');
    }
    $abspath = var_export(ABSPATH, true);
    $case_json = var_export(json_encode($case, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES), true);
    if ($mode === 'server_headers') {
        $script = <<<PHP
<?php
define('ABSPATH', {$abspath});
define('WPINC', 'wp-includes');
define('WP_DEBUG', true);
require_once ABSPATH . 'wp-includes/plugin.php';
require_once ABSPATH . 'wp-includes/load.php';
require_once ABSPATH . 'wp-includes/functions.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-server.php';
class Wprs_Cgi_Server extends WP_REST_Server {
    public function call_set_status(\$code) { \$this->set_status(\$code); }
}
\$_SERVER['SERVER_PROTOCOL'] = 'HTTP/1.1';
\$case = json_decode({$case_json}, true);
\$server = new Wprs_Cgi_Server();
\$out = [];
foreach (\$case['ops'] as \$op) {
    \$name = \$op[0];
    if (\$name === 'send_header') {
        \$server->send_header(\$op[1], \$op[2]);
    } elseif (\$name === 'send_headers') {
        \$server->send_headers(\$op[1]);
    } elseif (\$name === 'remove_header') {
        \$server->remove_header(\$op[1]);
    } elseif (\$name === 'set_status') {
        \$server->call_set_status(\$op[1]);
    }
    \$hdrs = array_values(array_filter(headers_list(), static fn(\$h) => !str_starts_with(strtolower(\$h), 'content-type:')));
    \$out[] = ['headers' => \$hdrs, 'status' => http_response_code()];
}
echo json_encode(\$out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
PHP;
    } else {
        $wp_debug = !empty($case['wp_debug']) ? 'true' : 'false';
        $script = <<<PHP
<?php
define('ABSPATH', {$abspath});
define('WPINC', 'wp-includes');
define('WP_DEBUG', {$wp_debug});
function __(\$text, \$domain = 'default') { return \$text; }
require_once ABSPATH . 'wp-includes/rest-api.php';
\$case = json_decode({$case_json}, true);
\$out = [];
foreach (\$case['ops'] as \$op) {
    header_remove();
    \$name = \$op[0];
    if (\$name === 'deprecated_function') {
        rest_handle_deprecated_function(\$op[1], \$op[2], \$op[3]);
    } elseif (\$name === 'deprecated_argument') {
        rest_handle_deprecated_argument(\$op[1], \$op[2], \$op[3]);
    } elseif (\$name === 'doing_it_wrong') {
        rest_handle_doing_it_wrong(\$op[1], \$op[2], \$op[3]);
    }
    \$hdrs = array_values(array_filter(headers_list(), static fn(\$h) => !str_starts_with(strtolower(\$h), 'content-type:')));
    \$out[] = \$hdrs;
}
echo json_encode(\$out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
PHP;
    }

    $descriptors = [
        0 => ['pipe', 'r'],
        1 => ['pipe', 'w'],
        2 => ['pipe', 'w'],
    ];
    $proc = proc_open([$php_cgi, '-d', 'expose_php=0'], $descriptors, $pipes);
    if (!is_resource($proc)) {
        throw new RuntimeException('Failed to spawn php-cgi');
    }
    fwrite($pipes[0], $script);
    fclose($pipes[0]);
    $stdout = stream_get_contents($pipes[1]);
    $stderr = stream_get_contents($pipes[2]);
    fclose($pipes[1]);
    fclose($pipes[2]);
    $rc = proc_close($proc);
    if ($rc !== 0) {
        throw new RuntimeException("php-cgi failed ($rc): $stderr $stdout");
    }
    $sep = strpos($stdout, "\r\n\r\n");
    $body = $sep !== false ? substr($stdout, $sep + 4) : $stdout;
    $decoded = json_decode($body, true);
    if (!is_array($decoded)) {
        throw new RuntimeException("Invalid JSON from php-cgi: $stdout ($stderr)");
    }
    return $decoded;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$cases = [];

foreach ($spec['cases'] as $entry) {
    $in = $entry['input'];
    $result = null;

    if ($function === 'WP_REST_Controller::register_routes') {
        $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
        $diw = [];
        add_filter('doing_it_wrong_trigger_error', '__return_false', 9999);
        add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) use (&$diw) {
            $diw[] = [$fn, $msg, $ver];
        }, 10, 3);
        try {
            $ctrl = new Wprs_Test_REST_Controller();
            $req = new WP_REST_Request('GET', '/test');
            $out = [];
            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'register_routes') {
                    $ctrl->register_routes();
                    $out[] = ['doing_it_wrong' => $diw];
                } elseif ($m === 'prepare_item_for_database') {
                    $out[] = $ctrl->call_protected('prepare_item_for_database', [$req]);
                } elseif ($m === 'prepare_item_for_response') {
                    $out[] = $ctrl->prepare_item_for_response(['id' => 1], $req);
                } else {
                    $out[] = $ctrl->$m($req);
                }
            }
            $result = wprs_rc_wire($out);
        } finally {
            $GLOBALS['wp_filter'] = $saved_filters;
        }
    } elseif ($function === 'WP_REST_Controller::get_item_schema' || $function === 'WP_REST_Controller::add_additional_fields_schema') {
        $saved_fields = $GLOBALS['wp_rest_additional_fields'] ?? null;
        $GLOBALS['wp_rest_additional_fields'] = $in['additional_fields'];
        $GLOBALS['wprs_rc_cb_log'] = [];
        try {
            $ctrl = new Wprs_Test_REST_Controller();
            $ctrl->test_base_schema = $in['base_schema'];
            $out = [];
            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'get_item_schema' || $m === 'get_public_item_schema' || $m === 'get_collection_params') {
                    $out[] = $ctrl->$m();
                } elseif ($m === 'get_object_type') {
                    $out[] = $ctrl->call_protected('get_object_type');
                } elseif ($m === 'get_context_param') {
                    $out[] = $ctrl->get_context_param($op[1]);
                } elseif ($m === 'get_endpoint_args_for_item_schema') {
                    $out[] = $ctrl->get_endpoint_args_for_item_schema($op[1]);
                } elseif ($m === 'sanitize_slug') {
                    $out[] = $ctrl->sanitize_slug($op[1]);
                } elseif ($m === 'get_fields_for_response') {
                    $req = new WP_REST_Request('GET', '/test');
                    foreach ($op[1] as $pk => $pv) {
                        $req->set_param($pk, $pv);
                    }
                    $out[] = $ctrl->get_fields_for_response($req);
                } elseif ($m === 'get_additional_fields') {
                    $out[] = $ctrl->call_protected('get_additional_fields', [$op[1]]);
                } elseif ($m === 'add_additional_fields_schema') {
                    $out[] = $ctrl->call_protected('add_additional_fields_schema', [$op[1]]);
                } elseif ($m === 'add_additional_fields_to_object') {
                    $GLOBALS['wprs_rc_cb_log'] = [];
                    $req = new WP_REST_Request('GET', '/test');
                    foreach ($op[2] as $pk => $pv) {
                        $req->set_param($pk, $pv);
                    }
                    $res = $ctrl->call_protected('add_additional_fields_to_object', [$op[1], $req]);
                    $out[] = ['data' => $res, 'calls' => $GLOBALS['wprs_rc_cb_log']];
                } elseif ($m === 'update_additional_fields_for_object') {
                    $GLOBALS['wprs_rc_cb_log'] = [];
                    $req = new WP_REST_Request('POST', '/test');
                    foreach ($op[2] as $pk => $pv) {
                        $req->set_param($pk, $pv);
                    }
                    $res = $ctrl->call_protected('update_additional_fields_for_object', [(object) $op[1], $req]);
                    $out[] = ['result' => $res, 'calls' => $GLOBALS['wprs_rc_cb_log']];
                }
            }
            $result = wprs_rc_wire($out);
        } finally {
            if ($saved_fields === null) {
                unset($GLOBALS['wp_rest_additional_fields']);
            } else {
                $GLOBALS['wp_rest_additional_fields'] = $saved_fields;
            }
        }
    } elseif ($function === 'WP_REST_Server::send_header') {
        $result = wprs_rc_wire(wprs_run_cgi_headers($in, 'server_headers'));
    } elseif ($function === 'WP_REST_Server::envelope_response') {
        $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
        $saved_raw = $GLOBALS['HTTP_RAW_POST_DATA'] ?? null;
        $had_raw = array_key_exists('HTTP_RAW_POST_DATA', $GLOBALS);
        try {
            $server = new Wprs_Test_REST_Server();
            $out = [];
            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'envelope_response') {
                    $resp = new WP_REST_Response($op[1], $op[2], $op[3]);
                    foreach ($op[4] as $link) {
                        $resp->add_link($link[0], $link[1], $link[2]);
                    }
                    $extra = $op[6];
                    $filter_cb = null;
                    if ($extra !== null) {
                        $filter_cb = static function ($env) use ($extra) {
                            return array_merge($env, $extra);
                        };
                        add_filter('rest_envelope_response', $filter_cb, 10, 1);
                    }
                    $env = $server->envelope_response($resp, $op[5]);
                    if ($filter_cb !== null) {
                        remove_filter('rest_envelope_response', $filter_cb, 10);
                    }
                    $out[] = $env;
                } elseif ($m === 'json_error') {
                    $status_seen = null;
                    $cb = static function ($sh, $code) use (&$status_seen) {
                        $status_seen = (int) $code;
                        return $sh;
                    };
                    add_filter('status_header', $cb, 10, 2);
                    $encoded = $server->call_protected('json_error', [$op[1], $op[2], $op[3]]);
                    remove_filter('status_header', $cb, 10);
                    $out[] = ['json' => $encoded, 'status' => $status_seen];
                } elseif ($m === 'get_json_last_error') {
                    switch ($op[1]) {
                        case 'none': json_encode('ok'); break;
                        case 'depth': json_encode([[[1]]], 0, 1); break;
                        case 'syntax': json_decode('{bad'); break;
                        case 'ctrl': json_decode("\"\x01\""); break;
                        case 'state': json_decode('[1}'); break;
                        case 'utf8': json_encode("\xB1\x31"); break;
                        case 'inf': json_encode(INF); break;
                    }
                    $out[] = $server->call_protected('get_json_last_error');
                } elseif ($m === 'get_raw_data') {
                    if ($op[1] === null) {
                        unset($GLOBALS['HTTP_RAW_POST_DATA']);
                        // php://input is empty in CLI; verify unset vs preset path
                        $out[] = WP_REST_Server::get_raw_data();
                    } else {
                        $GLOBALS['HTTP_RAW_POST_DATA'] = $op[1];
                        $out[] = WP_REST_Server::get_raw_data();
                    }
                }
            }
            $result = wprs_rc_wire($out);
        } finally {
            $GLOBALS['wp_filter'] = $saved_filters;
            if ($had_raw) {
                $GLOBALS['HTTP_RAW_POST_DATA'] = $saved_raw;
            } else {
                unset($GLOBALS['HTTP_RAW_POST_DATA']);
            }
        }
    } elseif ($function === 'rest_handle_deprecated_function') {
        $result = wprs_rc_wire(wprs_run_cgi_headers($in, 'deprecated'));
    }

    $cases[] = ['id' => $entry['id'], 'input' => $in, 'expected' => $result];
}

$sources = [
    'WP_REST_Controller::register_routes' => 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php',
    'WP_REST_Controller::get_item_schema' => 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php',
    'WP_REST_Controller::add_additional_fields_schema' => 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php',
    'WP_REST_Server::send_header' => 'wp-includes/rest-api/class-wp-rest-server.php',
    'WP_REST_Server::envelope_response' => 'wp-includes/rest-api/class-wp-rest-server.php',
    'rest_handle_deprecated_function' => 'wp-includes/rest-api.php',
];
$source = $sources[$function] ?? 'wp-includes/rest-api.php';

wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo "wrote " . count($cases) . " cases for $function\n";
