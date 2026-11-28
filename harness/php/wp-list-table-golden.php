<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/template.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';

function wprs_lt_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_lt_wire($key), wprs_lt_wire($item)];
        }
        return ['array' => $entries];
    }
    if ($value instanceof WP_Screen) {
        return wprs_lt_wire(['id' => $value->id, 'base' => $value->base]);
    }
    return $value;
}

class Wprs_Test_List_Table extends WP_List_Table {
    public $test_columns = [];
    public $test_hidden = [];
    public $test_sortable = [];
    public $test_views = [];
    public $test_bulk_actions = [];
    public $test_default_primary = null;
    public $test_primary_aria_key = null;

    public function get_columns() {
        return $this->test_columns;
    }

    protected function get_sortable_columns() {
        return $this->test_sortable;
    }

    protected function get_views() {
        return $this->test_views;
    }

    protected function get_bulk_actions() {
        return $this->test_bulk_actions;
    }

    protected function get_default_primary_column_name() {
        if (null !== $this->test_default_primary) {
            return $this->test_default_primary;
        }
        return parent::get_default_primary_column_name();
    }

    protected function column_default($item, $column_name) {
        return is_array($item) && isset($item[$column_name]) ? (string) $item[$column_name] : '';
    }

    protected function column_cb($item) {
        return is_array($item) && isset($item['cb']) ? (string) $item['cb'] : '';
    }

    protected function get_primary_column_aria_label($item) {
        if (null !== $this->test_primary_aria_key && is_array($item) && isset($item[$this->test_primary_aria_key])) {
            return (string) $item[$this->test_primary_aria_key];
        }
        return parent::get_primary_column_aria_label($item);
    }

    public function call_protected($method, $args = []) {
        return $this->$method(...$args);
    }

    public function set_column_headers_raw($val) {
        $this->_column_headers = $val;
    }

    public function reset_actions_cache() {
        $this->__unset('_actions');
    }

    public function get_modes() {
        return $this->modes;
    }
}

$wprs_lt_user_options = [];
$wprs_lt_posts_mode = 'list';
$wprs_lt_hidden_cols = [];

wp_set_current_user(1);

add_filter('get_user_option_my_per_page', function () use (&$wprs_lt_user_options) {
    return $wprs_lt_user_options['my_per_page'] ?? false;
});
add_filter('get_user_option_unset_per_page', function () use (&$wprs_lt_user_options) {
    return $wprs_lt_user_options['unset_per_page'] ?? false;
});
add_filter('get_user_option_user-settings', function () use (&$wprs_lt_posts_mode) {
    return 'posts_list_mode=' . $wprs_lt_posts_mode;
});
add_filter('hidden_columns', function ($hidden) use (&$wprs_lt_hidden_cols) {
    return $wprs_lt_hidden_cols;
}, 9999);

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    $_SERVER['HTTP_HOST'] = $spec['http_host'] ?? '127.0.0.1:8889';
    $_SERVER['REQUEST_URI'] = $spec['request_uri'] ?? '/wp-admin/edit.php';
    $_REQUEST = [];
    $_GET = [];
    $wprs_lt_user_options = [];
    $wprs_lt_posts_mode = $spec['posts_list_mode'] ?? 'list';
    $wprs_lt_hidden_cols = [];
    $GLOBALS['_updated_user_settings'] = null;
    $_COOKIE['wp-settings-1'] = 'posts_list_mode=' . $wprs_lt_posts_mode;
    // Reset get_column_headers static cache via filter
    $table = new Wprs_Test_List_Table($spec['construct_args'] ?? []);

    $expected = [];
    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;
        if ('set_env' === $fn) {
            $e = $op[1];
            if (array_key_exists('request', $e)) {
                $_REQUEST = $e['request'];
            }
            if (array_key_exists('get', $e)) {
                $_GET = $e['get'];
            }
            if (array_key_exists('user_options', $e)) {
                $wprs_lt_user_options = $e['user_options'];
            }
            if (array_key_exists('posts_list_mode', $e)) {
                $wprs_lt_posts_mode = $e['posts_list_mode'];
                $GLOBALS['_updated_user_settings'] = null;
                $_COOKIE['wp-settings-1'] = 'posts_list_mode=' . $wprs_lt_posts_mode;
            }
            if (array_key_exists('request_uri', $e)) {
                $_SERVER['REQUEST_URI'] = $e['request_uri'];
            }
        } elseif ('set_table' === $fn) {
            $t = $op[1];
            if (array_key_exists('items', $t)) {
                $table->items = $t['items'];
            }
            if (array_key_exists('columns', $t)) {
                $table->test_columns = $t['columns'];
                $table->set_column_headers_raw(null);
            }
            if (array_key_exists('hidden_columns', $t)) {
                $wprs_lt_hidden_cols = $t['hidden_columns'];
                $table->set_column_headers_raw(null);
            }
            if (array_key_exists('sortable_columns', $t)) {
                $table->test_sortable = $t['sortable_columns'];
                $table->set_column_headers_raw(null);
            }
            if (array_key_exists('views', $t)) {
                $table->test_views = $t['views'];
            }
            if (array_key_exists('bulk_actions', $t)) {
                $table->test_bulk_actions = $t['bulk_actions'];
                $table->reset_actions_cache();
            }
            if (array_key_exists('default_primary', $t)) {
                $table->test_default_primary = $t['default_primary'];
                $table->set_column_headers_raw(null);
            }
            if (array_key_exists('primary_aria_label_key', $t)) {
                $table->test_primary_aria_key = $t['primary_aria_label_key'];
            }
            if (array_key_exists('column_headers', $t)) {
                $table->set_column_headers_raw($t['column_headers']);
            }
        } elseif ('reconstruct' === $fn) {
            $table = new Wprs_Test_List_Table($op[1] ?? []);
            $scr = $table->screen;
            $res = [
                'args' => $table->_args,
                'screen_id' => $scr->id,
                'screen_base' => $scr->base,
                'modes' => $table->get_modes(),
            ];
        } elseif ('__get' === $fn) {
            $res = $table->__get($op[1]);
        } elseif ('__set' === $fn) {
            $table->__set($op[1], $op[2]);
            $res = null;
        } elseif ('__isset' === $fn) {
            $res = $table->__isset($op[1]);
        } elseif ('__unset' === $fn) {
            $table->__unset($op[1]);
            $res = null;
        } elseif ('__call' === $fn) {
            $res = $table->__call($op[1], $op[2] ?? []);
        } elseif ('set_pagination_args' === $fn) {
            $table->call_protected('set_pagination_args', [$op[1]]);
            $res = $table->_pagination_args;
        } elseif (in_array($fn, [
            'no_items', 'views', 'bulk_actions', 'view_switcher',
            'print_column_headers', 'print_table_description',
            'display_tablenav', 'extra_tablenav', 'display_rows_or_placeholder',
            'display_rows', 'single_row', 'single_row_columns', '_js_vars',
        ], true)) {
            ob_start();
            $table->call_protected($fn, array_slice($op, 1));
            $res = ob_get_clean();
        } else {
            $res = $table->call_protected($fn, array_slice($op, 1));
        }
        $expected[] = wprs_lt_wire($res);
    }

    $case['expected'] = $expected;
}
unset($case);

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-admin/includes/class-wp-list-table.php::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
