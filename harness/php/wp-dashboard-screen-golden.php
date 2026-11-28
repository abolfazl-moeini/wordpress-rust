<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/template.php';
require_once ABSPATH . 'wp-admin/includes/screen.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
require_once ABSPATH . 'wp-admin/includes/list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-list-table-compat.php';
require_once ABSPATH . 'wp-admin/includes/dashboard.php';
require_once ABSPATH . 'wp-admin/includes/misc.php';

function wprs_ds_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_ds_wire($key), wprs_ds_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_ds_ctrl($widget, $args) {
    echo 'ctrl:' . $args['id'];
}

class Wprs_Test_List_Table extends WP_List_Table {
    public $test_rows = '';
    public function prepare_items() {}
    public function display_rows() {
        echo $this->test_rows;
    }
    public function display_rows_or_placeholder() {
        echo $this->test_rows;
    }
    public function get_columns() {
        return ['title' => 'Title'];
    }
    public function call_months_dropdown($post_type) {
        $this->months_dropdown($post_type);
    }
    public function set_pag($args) {
        $this->set_pagination_args($args);
    }
}

wp_set_current_user(1);

$wprs_ds_hidden_boxes = [];
$wprs_ds_hidden_cols = [];
$wprs_ds_browser_cache = false;
$wprs_ds_php_cache = false;
$wprs_ds_php_acceptable = null;
$wprs_ds_months = false;
$wprs_ds_disable_months = false;

add_filter('hidden_meta_boxes', function ($hidden, $screen) use (&$wprs_ds_hidden_boxes) {
    return $wprs_ds_hidden_boxes[$screen->id] ?? $hidden;
}, 9999, 2);

add_filter('hidden_columns', function ($hidden, $screen) use (&$wprs_ds_hidden_cols) {
    return $wprs_ds_hidden_cols[$screen->id] ?? $hidden;
}, 9999, 2);

add_filter('pre_months_dropdown_query', function () use (&$wprs_ds_months) {
    return $wprs_ds_months;
}, 9999);

add_filter('disable_months_dropdown', function () use (&$wprs_ds_disable_months) {
    return $wprs_ds_disable_months;
}, 9999);

add_filter('wp_is_php_version_acceptable', function ($val) use (&$wprs_ds_php_acceptable) {
    return null !== $wprs_ds_php_acceptable ? $wprs_ds_php_acceptable : $val;
}, 9999);

add_filter('admin_url', function ($url, $path) {
    return 'http://127.0.0.1:8889/wp-admin/' . ltrim((string) $path, '/');
}, 9999, 2);

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    $GLOBALS['current_screen'] = null;
    $GLOBALS['wp_meta_boxes'] = [];
    $GLOBALS['wp_dashboard_control_callbacks'] = [];
    $wprs_ds_hidden_boxes = [];
    $wprs_ds_hidden_cols = [];
    $wprs_ds_php_acceptable = null;
    $compat = null;
    $expected = [];

    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;

        if ('get_current_screen' === $fn) {
            $s = get_current_screen();
            $res = $s ? $s->id : null;
        } elseif ('set_current_screen' === $fn) {
            set_current_screen($op[1]);
            $s = get_current_screen();
            $res = $s ? $s->id : null;
        } elseif ('add_screen_option' === $fn) {
            add_screen_option($op[1], $op[2]);
            $s = get_current_screen();
            $res = $s ? $s->get_option($op[1]) : null;
        } elseif ('register_column_headers' === $fn) {
            register_column_headers($op[1], $op[2]);
        } elseif ('get_column_headers' === $fn) {
            $res = get_column_headers($op[1]);
        } elseif ('add_meta_box' === $fn) {
            add_meta_box($op[1], $op[2], '__return_null', $op[3], $op[4], $op[5], $op[6]);
        } elseif ('set_hidden_meta_boxes' === $fn) {
            $wprs_ds_hidden_boxes[$op[1]] = $op[2];
        } elseif ('set_hidden_columns' === $fn) {
            $wprs_ds_hidden_cols[$op[1]] = $op[2];
        } elseif ('meta_box_prefs' === $fn) {
            ob_start();
            meta_box_prefs($op[1]);
            $res = ob_get_clean();
        } elseif ('_get_list_table' === $fn) {
            $t = _get_list_table($op[1], ['screen' => $op[2]]);
            $res = $t ? get_class($t) : false;
        } elseif ('compat_construct' === $fn) {
            $compat = new _WP_List_Table_Compat($op[1], $op[2]);
        } elseif ('compat_get_columns' === $fn) {
            $res = $compat->get_columns();
        } elseif ('compat_get_column_info' === $fn) {
            $rm = new ReflectionMethod(_WP_List_Table_Compat::class, 'get_column_info');
            $rm->setAccessible(true);
            $res = $rm->invoke($compat);
        } elseif ('list_table_abstract' === $fn) {
            $method = $op[1];
            $code = 'require_once ' . var_export(ABSPATH . 'wp-admin/includes/class-wp-list-table.php', true) . '; '
                . '$r = new ReflectionClass("WP_List_Table"); '
                . '$t = $r->newInstanceWithoutConstructor(); '
                . '$t->' . $method . '();';
            $res = shell_exec(escapeshellarg(PHP_BINARY) . ' -r ' . escapeshellarg($code));
        } elseif ('months_dropdown' === $fn) {
            $wprs_ds_months = array_map(function ($p) {
                return (object) ['year' => $p[0], 'month' => $p[1]];
            }, $op[1]);
            $_GET['m'] = $op[2];
            $wprs_ds_disable_months = (bool) $op[4];
            $t = new Wprs_Test_List_Table(['screen' => 'edit-post']);
            ob_start();
            $t->call_months_dropdown('post');
            $res = ob_get_clean();
            unset($_GET['m']);
            $wprs_ds_disable_months = false;
        } elseif ('ajax_response' === $fn) {
            $rows = $op[1];
            $ti = $op[2];
            $tp = $op[3];
            $code = 'function _n($s, $p, $n) { return $n == 1 ? $s : $p; } '
                . 'function number_format_i18n($n) { return number_format((float)$n); } '
                . 'function wp_json_encode($v) { return json_encode($v); } '
                . 'require_once ' . var_export(ABSPATH . 'wp-admin/includes/class-wp-list-table.php', true) . '; '
                . 'class T extends WP_List_Table { '
                . '  public function __construct() {} '
                . '  public function prepare_items() {} '
                . '  public function display_rows_or_placeholder() { echo ' . var_export($rows, true) . '; } '
                . '  public function set_p($a) { $this->_pagination_args = $a; } '
                . '} '
                . '$t = new T(); '
                . '$p = []; '
                . (null !== $ti ? '$p["total_items"] = ' . (int)$ti . '; ' : '')
                . (null !== $tp ? '$p["total_pages"] = ' . (int)$tp . '; ' : '')
                . '$t->set_p($p); '
                . '$t->ajax_response();';
            $res = shell_exec(escapeshellarg(PHP_BINARY) . ' -r ' . escapeshellarg($code));
        } elseif ('wp_add_dashboard_widget' === $fn) {
            $_SERVER['REQUEST_URI'] = $op[10];
            if (null === $op[9]) {
                unset($_GET['edit']);
            } else {
                $_GET['edit'] = $op[9];
            }
            wp_add_dashboard_widget($op[1], $op[2], $op[3], $op[4], $op[5], $op[6], $op[7]);
            unset($_GET['edit']);
            $sid = get_current_screen()->id;
            $snap = [];
            foreach ($GLOBALS['wp_meta_boxes'][$sid] ?? [] as $ck => $pm) {
                foreach ($pm as $pk => $bm) {
                    if (isset($bm[$op[1]])) {
                        $snap = [
                            'context' => $ck,
                            'priority' => $pk,
                            'title' => $bm[$op[1]]['title'],
                            'callback' => $bm[$op[1]]['callback'],
                        ];
                    }
                }
            }
            $res = $snap;
        } elseif ('wp_dashboard_trigger_widget_control' === $fn) {
            ob_start();
            wp_dashboard_trigger_widget_control($op[1]);
            $res = ob_get_clean();
        } elseif ('_wp_dashboard_control_callback' === $fn) {
            ob_start();
            _wp_dashboard_control_callback('', ['id' => $op[1]]);
            $html = ob_get_clean();
            // Strip nonce hidden inputs so output is deterministic (nonces are time/session-bound).
            $html = preg_replace('/<input type="hidden" id="dashboard-widget-nonce"[^>]*><input type="hidden" name="_wp_http_referer"[^>]*>/', '', $html);
            $res = $html;
        } elseif ('wp_dashboard' === $fn) {
            $GLOBALS['wp_meta_boxes'] = [];
            $s = get_current_screen();
            $ref = new ReflectionProperty(WP_Screen::class, 'columns');
            $ref->setAccessible(true);
            $ref->setValue($s, (int) $op[1]);
            ob_start();
            wp_dashboard();
            $html = ob_get_clean();
            $html = preg_replace('/<input type="hidden" id="(?:closedpostboxesnonce|meta-box-order-nonce)"[^>]*>/', '', $html);
            $res = $html;
        } elseif ('wp_dashboard_empty' === $fn) {
            ob_start();
            wp_dashboard_empty();
            $res = ob_get_clean();
        } elseif ('wp_print_community_events_markup' === $fn) {
            ob_start();
            wp_print_community_events_markup();
            $res = ob_get_clean();
        } elseif ('wp_print_community_events_templates' === $fn) {
            ob_start();
            wp_print_community_events_templates();
            $res = ob_get_clean();
        } elseif ('wp_check_browser_version' === $fn) {
            $_SERVER['HTTP_USER_AGENT'] = $op[1];
            $key = 'browser_' . md5($op[1]);
            $cb = function () use ($op) {
                return null === $op[2] ? false : $op[2];
            };
            add_filter("pre_site_transient_{$key}", $cb, 9999);
            $res = wp_check_browser_version();
            remove_filter("pre_site_transient_{$key}", $cb, 9999);
        } elseif ('dashboard_browser_nag_class' === $fn) {
            $_SERVER['HTTP_USER_AGENT'] = 'TestUA/1.0';
            $key = 'browser_' . md5('TestUA/1.0');
            $cb = function () use ($op) {
                return $op[2];
            };
            add_filter("pre_site_transient_{$key}", $cb, 9999);
            $res = dashboard_browser_nag_class($op[1]);
            remove_filter("pre_site_transient_{$key}", $cb, 9999);
        } elseif ('wp_dashboard_browser_nag' === $fn) {
            $_SERVER['HTTP_USER_AGENT'] = $op[1] ? 'TestUA/1.0' : '';
            $GLOBALS['is_IE'] = (bool) $op[2];
            $key = 'browser_' . md5('TestUA/1.0');
            $cb = function () use ($op) {
                return $op[1];
            };
            add_filter("pre_site_transient_{$key}", $cb, 9999);
            ob_start();
            wp_dashboard_browser_nag();
            $res = ob_get_clean();
            remove_filter("pre_site_transient_{$key}", $cb, 9999);
            $GLOBALS['is_IE'] = false;
        } elseif ('wp_check_php_version' === $fn) {
            $key = 'php_check_' . md5(PHP_VERSION);
            $wprs_ds_php_acceptable = $op[2];
            $cb = function () use ($op) {
                return null === $op[1] ? false : $op[1];
            };
            add_filter("pre_site_transient_{$key}", $cb, 9999);
            $res = wp_check_php_version();
            remove_filter("pre_site_transient_{$key}", $cb, 9999);
            $wprs_ds_php_acceptable = null;
        } elseif ('dashboard_php_nag_class' === $fn) {
            $key = 'php_check_' . md5(PHP_VERSION);
            $cb = function () use ($op) {
                return $op[2];
            };
            add_filter("pre_site_transient_{$key}", $cb, 9999);
            $res = dashboard_php_nag_class($op[1]);
            remove_filter("pre_site_transient_{$key}", $cb, 9999);
        } elseif ('wp_dashboard_php_nag' === $fn) {
            $key = 'php_check_' . md5(PHP_VERSION);
            if ($op[1] === false) {
                // Force wp_check_php_version to fail without hitting network:
                $http_cb = function () {
                    return new WP_Error('blocked', 'blocked');
                };
                add_filter('pre_http_request', $http_cb, 9999);
                delete_site_transient($key);
                ob_start();
                wp_dashboard_php_nag();
                $res = ob_get_clean();
                remove_filter('pre_http_request', $http_cb, 9999);
            } else {
                $cb = function () use ($op) {
                    return $op[1];
                };
                add_filter("pre_site_transient_{$key}", $cb, 9999);
                ob_start();
                wp_dashboard_php_nag();
                $res = ob_get_clean();
                remove_filter("pre_site_transient_{$key}", $cb, 9999);
            }
        }
        $expected[] = wprs_ds_wire($res);
    }

    $case['expected'] = $expected;
}
unset($case);

$src_map = [
    'get_column_headers' => 'wp-admin/includes/screen.php',
    '_get_list_table' => 'wp-admin/includes/list-table.php',
    'wp_print_community_events_markup' => 'wp-admin/includes/dashboard.php',
    'wp_dashboard_browser_nag' => 'wp-admin/includes/dashboard.php',
];

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $src_map[$input['function']] . '::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
