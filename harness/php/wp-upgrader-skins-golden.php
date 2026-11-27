<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/misc.php';
require_once ABSPATH . 'wp-admin/includes/file.php';
require_once ABSPATH . 'wp-admin/includes/plugin.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-automatic-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-ajax-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-plugin-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-theme-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-language-pack-upgrader-skin.php';

function wprs_us_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_us_wire($key), wprs_us_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_us_make_error($list) {
    $e = new WP_Error();
    foreach ($list as $item) {
        $e->add($item[0], $item[1], $item[2] ?? '');
    }
    return $e;
}

function wprs_us_make_msg($v) {
    if (is_array($v) && array_key_exists('wp_error', $v)) {
        return wprs_us_make_error($v['wp_error']);
    }
    return $v;
}

function wprs_us_norm_nonce($html) {
    return preg_replace('/_wpnonce=[0-9a-f]+/', '_wpnonce=NONCE', $html);
}

$GLOBALS['wprs_us_capturing'] = false;
$GLOBALS['wprs_us_buf'] = '';
ob_start(function ($chunk) {
    if (!empty($GLOBALS['wprs_us_capturing'])) {
        $GLOBALS['wprs_us_buf'] .= $chunk;
        return '';
    }
    return $chunk;
}, 0, PHP_OUTPUT_HANDLER_FLUSHABLE);

function wprs_us_capture(callable $fn) {
    $GLOBALS['wprs_us_buf'] = '';
    $GLOBALS['wprs_us_capturing'] = true;
    $fn();
    @ob_flush();
    $GLOBALS['wprs_us_capturing'] = false;
    return $GLOBALS['wprs_us_buf'];
}

class Wprs_Mock_Upgrader {
    public $strings = [];
    public $result = [];
    public $pinfo = '';
    public $tinfo = null;
    public $lp_name = '';
    public function plugin_info() { return $this->pinfo; }
    public function theme_info() { return $this->tinfo; }
    public function get_name_for_update($u) { return $this->lp_name; }
}

class Wprs_Mock_Skin_Theme {
    public $name;
    public $template;
    public function __construct($n, $t) { $this->name = $n; $this->template = $t; }
    public function display($h) { return 'Name' === $h ? $this->name : ''; }
    public function get_template() { return $this->template; }
}

wp_set_current_user(1);

add_filter('admin_url', function ($url, $path) {
    return 'http://127.0.0.1:8889/wp-admin/' . ltrim((string) $path, '/');
}, 9999, 2);
add_filter('filesystem_method', function () { return 'direct'; }, 9999);

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    $skin = new WP_Upgrader_Skin();
    $auto_skin = new Automatic_Upgrader_Skin();
    $ajax_skin = new WP_Ajax_Upgrader_Skin();
    $plugin_skin = new Plugin_Upgrader_Skin();
    $theme_skin = new Theme_Upgrader_Skin();
    $lp_skin = new Language_Pack_Upgrader_Skin();
    $expected = [];

    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;

        if ('skin_construct' === $fn) {
            $skin = new WP_Upgrader_Skin($op[1]);
            $res = $skin->options['title'];
        } elseif ('skin_set_upgrader' === $fn) {
            $u = new Wprs_Mock_Upgrader();
            $u->strings = $op[1];
            $skin->set_upgrader($u);
        } elseif ('skin_add_strings' === $fn) {
            $skin->add_strings();
        } elseif ('skin_set_result' === $fn) {
            $skin->set_result(wprs_us_make_msg($op[1]));
        } elseif ('skin_req_fs' === $fn) {
            $res = (bool) $skin->request_filesystem_credentials();
        } elseif ('skin_header' === $fn) {
            ob_start(); $skin->header(); $res = ob_get_clean();
        } elseif ('skin_footer' === $fn) {
            ob_start(); $skin->footer(); $res = ob_get_clean();
        } elseif ('skin_feedback' === $fn) {
            $res = wprs_us_capture(function () use ($skin, $op) { $skin->feedback($op[1], ...($op[2] ?? [])); });
        } elseif ('skin_error' === $fn) {
            $res = wprs_us_capture(function () use ($skin, $op) { $skin->error(wprs_us_make_msg($op[1])); });
        } elseif ('skin_before' === $fn) {
            ob_start(); $skin->before(); $res = ob_get_clean();
        } elseif ('skin_after' === $fn) {
            ob_start(); $skin->after(); $res = ob_get_clean();
        } elseif ('skin_bulk_header' === $fn) {
            ob_start(); $skin->bulk_header(); $res = ob_get_clean();
        } elseif ('skin_bulk_footer' === $fn) {
            ob_start(); $skin->bulk_footer(); $res = ob_get_clean();
        } elseif ('skin_decrement' === $fn) {
            $rm = new ReflectionMethod($skin, 'decrement_update_count');
            $rm->setAccessible(true);
            ob_start(); $rm->invoke($skin, $op[1]); $res = ob_get_clean();
        } elseif ('skin_hide_process_failed' === $fn) {
            $res = $skin->hide_process_failed(wprs_us_make_error($op[1]));
        } elseif ('auto_reset' === $fn) {
            $auto_skin = new Automatic_Upgrader_Skin();
            $u = new Wprs_Mock_Upgrader();
            $u->strings = $op[1];
            $auto_skin->set_upgrader($u);
        } elseif ('auto_req_fs' === $fn) {
            $res = (bool) $auto_skin->request_filesystem_credentials(false, $op[1]);
        } elseif ('auto_feedback' === $fn) {
            $auto_skin->feedback(wprs_us_make_msg($op[1]), ...($op[2] ?? []));
        } elseif ('auto_header_footer' === $fn) {
            $auto_skin->header();
            echo $op[1];
            $auto_skin->footer();
        } elseif ('auto_get_messages' === $fn) {
            $res = $auto_skin->get_upgrade_messages();
        } elseif ('ajax_construct' === $fn) {
            $ajax_skin = new WP_Ajax_Upgrader_Skin($op[1]);
            $u = new Wprs_Mock_Upgrader();
            $u->strings = $op[2];
            $ajax_skin->set_upgrader($u);
        } elseif ('ajax_error' === $fn) {
            $ajax_skin->error(wprs_us_make_msg($op[1]), ...($op[2] ?? []));
        } elseif ('ajax_feedback' === $fn) {
            $ajax_skin->feedback(wprs_us_make_msg($op[1]), ...($op[2] ?? []));
        } elseif ('ajax_get_error_codes' === $fn) {
            $res = $ajax_skin->get_errors()->get_error_codes();
        } elseif ('ajax_get_error_messages' === $fn) {
            $res = $ajax_skin->get_error_messages();
        } elseif ('plugin_skin_construct' === $fn) {
            $plugin_skin = new Plugin_Upgrader_Skin($op[1]);
            $plugin_skin->plugin_active = (bool) $op[2];
            $plugin_skin->plugin_network_active = (bool) $op[3];
            $res = $plugin_skin->options['title'];
        } elseif ('plugin_skin_after' === $fn) {
            $u = new Wprs_Mock_Upgrader();
            $u->pinfo = $op[2];
            $plugin_skin->set_upgrader($u);
            $plugin_skin->set_result(wprs_us_make_msg($op[1]));
            $res = wprs_us_norm_nonce(wprs_us_capture(function () use ($plugin_skin) { $plugin_skin->after(); }));
        } elseif ('theme_skin_construct' === $fn) {
            $theme_skin = new Theme_Upgrader_Skin($op[1]);
            $res = $theme_skin->options['title'];
        } elseif ('theme_skin_after' === $fn) {
            $u = new Wprs_Mock_Upgrader();
            $u->result = ['destination_name' => $op[3]];
            $u->tinfo = null !== $op[2] ? new Wprs_Mock_Skin_Theme($op[2], $op[4]) : false;
            $theme_skin->set_upgrader($u);
            $theme_skin->set_result(wprs_us_make_msg($op[1]));
            $cb = function () use ($op) { return $op[5]; };
            add_filter('stylesheet', $cb, 9999);
            $res = wprs_us_norm_nonce(wprs_us_capture(function () use ($theme_skin) { $theme_skin->after(); }));
            remove_filter('stylesheet', $cb, 9999);
        } elseif ('lp_skin_construct' === $fn) {
            $lp_skin = new Language_Pack_Upgrader_Skin($op[1]);
            $res = $lp_skin->display_footer_actions;
        } elseif ('lp_skin_before' === $fn) {
            $u = new Wprs_Mock_Upgrader();
            $u->lp_name = $op[1];
            $lp_skin->set_upgrader($u);
            $lp_skin->language_update = (object) ['language' => $op[2]];
            $res = wprs_us_capture(function () use ($lp_skin) { $lp_skin->before(); });
        } elseif ('lp_skin_error' === $fn) {
            $res = wprs_us_capture(function () use ($lp_skin, $op) { $lp_skin->error(wprs_us_make_msg($op[1])); });
        } elseif ('lp_skin_after' === $fn) {
            $res = wprs_us_capture(function () use ($lp_skin) { $lp_skin->after(); });
        } elseif ('lp_skin_bulk_footer' === $fn) {
            $lp_skin->set_result(wprs_us_make_msg($op[1]));
            $res = wprs_us_capture(function () use ($lp_skin) { $lp_skin->bulk_footer(); });
        }
        $expected[] = wprs_us_wire($res);
    }

    $case['expected'] = $expected;
}
unset($case);

$src_map = [
    'WP_Upgrader_Skin::__construct' => 'wp-admin/includes/class-wp-upgrader-skin.php',
    'Automatic_Upgrader_Skin::feedback' => 'wp-admin/includes/class-automatic-upgrader-skin.php',
    'Language_Pack_Upgrader_Skin::__construct' => 'wp-admin/includes/class-language-pack-upgrader-skin.php',
];

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $src_map[$input['function']] . '::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
