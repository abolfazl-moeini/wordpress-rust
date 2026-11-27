<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/template.php';
require_once ABSPATH . 'wp-admin/includes/misc.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';

function wprs_tm_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_tm_wire($key), wprs_tm_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_tm_rmdir($dir) {
    if (!is_dir($dir)) {
        return;
    }
    foreach (scandir($dir) as $entry) {
        if ('.' === $entry || '..' === $entry) {
            continue;
        }
        $path = $dir . '/' . $entry;
        if (is_dir($path)) {
            wprs_tm_rmdir($path);
        } else {
            @unlink($path);
        }
    }
    @rmdir($dir);
}

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

$wprs_admin_url_base = 'http://127.0.0.1:8889/wp-admin/';
add_filter('admin_url', function ($url, $path) use (&$wprs_admin_url_base) {
    return rtrim($wprs_admin_url_base, '/') . '/' . ltrim((string) $path, '/');
}, 9999, 2);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    $wprs_admin_url_base = $spec['admin_url'] ?? 'http://127.0.0.1:8889/wp-admin/';

    $GLOBALS['wp_meta_boxes'] = [];
    $GLOBALS['wp_settings_sections'] = [];
    $GLOBALS['wp_settings_fields'] = [];
    $GLOBALS['wp_settings_errors'] = [];
    unset($_GET['settings-updated'], $_REQUEST['s']);
    $GLOBALS['pagenow'] = '';
    $GLOBALS['file'] = '';
    $GLOBALS['plugin'] = '';

    $tmp_dir = null;
    if (!empty($spec['use_tmp'])) {
        $tmp_dir = sys_get_temp_dir() . '/wprs-tpl-misc-php-' . getmypid() . '-' . uniqid('', true);
        mkdir($tmp_dir, 0777, true);
        foreach (($spec['files'] ?? []) as $rel => $content) {
            file_put_contents($tmp_dir . '/' . $rel, $content);
        }
    }

    $expected = [];
    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;
        if ('set_ctx' === $fn) {
            $ctx = $op[1];
            if (array_key_exists('current_screen_id', $ctx)) {
                set_current_screen($ctx['current_screen_id']);
            }
            if (array_key_exists('settings_updated', $ctx)) {
                if ($ctx['settings_updated']) {
                    $_GET['settings-updated'] = 'true';
                } else {
                    unset($_GET['settings-updated']);
                }
            }
            if (array_key_exists('request_s', $ctx)) {
                if (null === $ctx['request_s']) {
                    unset($_REQUEST['s']);
                } else {
                    $_REQUEST['s'] = $ctx['request_s'];
                }
            }
            if (array_key_exists('post_password', $ctx)) {
                $GLOBALS['post'] = (object) ['post_password' => $ctx['post_password']];
            }
            if (array_key_exists('pagenow', $ctx)) {
                $GLOBALS['pagenow'] = $ctx['pagenow'];
            }
            if (array_key_exists('plugin_editor_file', $ctx)) {
                $GLOBALS['file'] = $ctx['plugin_editor_file'];
            }
            if (array_key_exists('plugin_editor_plugin', $ctx)) {
                $GLOBALS['plugin'] = $ctx['plugin_editor_plugin'];
            }
            if (array_key_exists('get_vars', $ctx)) {
                $_GET = array_merge($_GET, $ctx['get_vars']);
            }
            if (array_key_exists('post_vars', $ctx)) {
                $_POST = array_merge($_POST, $ctx['post_vars']);
            }
            $res = null;
        } elseif ('convert_to_screen' === $fn) {
            $scr = convert_to_screen($op[1]);
            $res = [$scr->id, $scr->base];
        } elseif ('dump_meta_boxes' === $fn) {
            $res = $GLOBALS['wp_meta_boxes'];
        } elseif ('dump_settings_reg' === $fn) {
            $res = [
                'sections' => $GLOBALS['wp_settings_sections'],
                'fields' => $GLOBALS['wp_settings_fields'],
            ];
        } elseif ('settings_errors' === $fn) {
            ob_start();
            settings_errors($op[1] ?? '', $op[2] ?? false, $op[3] ?? false);
            $res = ob_get_clean();
        } elseif ('submit_button' === $fn) {
            ob_start();
            submit_button($op[1] ?? '', $op[2] ?? 'primary', $op[3] ?? 'submit', $op[4] ?? true, $op[5] ?? '');
            $res = ob_get_clean();
        } elseif ('wp_star_rating' === $fn) {
            ob_start();
            $ret = wp_star_rating($op[1] ?? []);
            $echoed = ob_get_clean();
            $res = [$ret, $echoed];
        } elseif (in_array($fn, ['_local_storage_notice', '_wp_posts_page_notice', '_admin_search_query', 'wp_comment_trashnotice', 'the_post_password', 'wp_page_reload_on_back_button_js'], true)) {
            ob_start();
            $fn();
            $res = ob_get_clean();
        } elseif ('wp_admin_viewport_meta' === $fn) {
            ob_start();
            wp_admin_viewport_meta();
            $res = ob_get_clean();
        } elseif ('show_message' === $fn) {
            $arg = null !== ($op[2] ?? null) ? new WP_Error('err', $op[1], $op[2]) : $op[1];
            $captured = '';
            ob_start(function ($buf) use (&$captured) {
                $captured .= $buf;
                return '';
            });
            show_message($arg);
            $res = $captured;
        } elseif ('extract_from_markers' === $fn) {
            $full = null !== $tmp_dir ? ($tmp_dir . '/' . $op[1]) : $op[1];
            $res = extract_from_markers($full, $op[2]);
        } elseif ('insert_with_markers' === $fn) {
            $full = null !== $tmp_dir ? ($tmp_dir . '/' . $op[1]) : $op[1];
            $res = insert_with_markers($full, $op[2], $op[3]);
        } elseif ('read_file' === $fn) {
            $full = null !== $tmp_dir ? ($tmp_dir . '/' . $op[1]) : $op[1];
            $res = file_get_contents($full);
        } elseif ('wp_print_plugin_file_tree' === $fn) {
            ob_start();
            wp_print_plugin_file_tree($op[1]);
            $res = ob_get_clean();
        } elseif ('wp_reset_vars' === $fn) {
            wp_reset_vars($op[1]);
            $snap = [];
            foreach ($op[1] as $v) {
                $snap[$v] = $GLOBALS[$v];
            }
            $res = $snap;
        } elseif ('_wp_privacy_settings_filter_draft_page_titles' === $fn) {
            $page = (object) ['post_status' => $op[2]];
            $res = _wp_privacy_settings_filter_draft_page_titles($op[1], $page);
        } else {
            $call_args = array_slice($op, 1);
            $res = $fn(...$call_args);
        }
        $expected[] = wprs_tm_wire($res);
    }

    if (null !== $tmp_dir) {
        wprs_tm_rmdir($tmp_dir);
    }
    $case['expected'] = $expected;
}
unset($case);

$source = in_array($input['function'], ['extract_from_markers', 'wp_make_theme_file_tree'], true)
    ? 'wp-admin/includes/misc.php'
    : 'wp-admin/includes/template.php';

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
