<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/plugin.php';

function wprs_plugin_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_plugin_wire($key), wprs_plugin_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_plugin_rmdir_recursive($dir) {
    if (!is_dir($dir)) {
        return;
    }
    foreach (scandir($dir) as $entry) {
        if ('.' === $entry || '..' === $entry) {
            continue;
        }
        $path = $dir . '/' . $entry;
        if (is_dir($path)) {
            wprs_plugin_rmdir_recursive($path);
        } else {
            @unlink($path);
        }
    }
    @rmdir($dir);
}

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

$wprs_test_caps = [];
$wprs_cap_filter = function ($allcaps, $caps, $args_cap) use (&$wprs_test_caps) {
    $out = [];
    foreach ($wprs_test_caps as $c) {
        $out[$c] = true;
    }
    return $out;
};
add_filter('user_has_cap', $wprs_cap_filter, 9999, 3);

$wprs_admin_url_base = 'http://127.0.0.1:8889/wp-admin/';
$wprs_admin_url_filter = function ($url, $path) use (&$wprs_admin_url_base) {
    return rtrim($wprs_admin_url_base, '/') . '/' . ltrim((string) $path, '/');
};
add_filter('admin_url', $wprs_admin_url_filter, 9999, 2);

$wprs_active_plugins_override = null;
$wprs_active_plugins_filter = function ($pre) use (&$wprs_active_plugins_override) {
    return null === $wprs_active_plugins_override ? $pre : $wprs_active_plugins_override;
};
add_filter('pre_option_active_plugins', $wprs_active_plugins_filter, 9999);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];

    // Reset globals for each case cleanly.
    $GLOBALS['menu'] = [];
    $GLOBALS['submenu'] = [];
    $GLOBALS['admin_page_hooks'] = $spec['admin_page_hooks'] ?? [];
    $GLOBALS['_registered_pages'] = [];
    $GLOBALS['_parent_pages'] = [];
    $GLOBALS['_wp_real_parent_file'] = $spec['wp_real_parent_file'] ?? [];
    $GLOBALS['_wp_menu_nopriv'] = [];
    $GLOBALS['_wp_submenu_nopriv'] = [];
    $GLOBALS['pagenow'] = '';
    $GLOBALS['typenow'] = '';
    unset($GLOBALS['plugin_page']);
    $GLOBALS['parent_file'] = '';
    $GLOBALS['title'] = '';
    unset($_GET['page']);
    $GLOBALS['allowed_options'] = [];
    $GLOBALS['new_allowed_options'] = null;

    if (array_key_exists('paused_plugins', $spec) && null !== $spec['paused_plugins']) {
        $GLOBALS['_paused_plugins'] = $spec['paused_plugins'];
    } else {
        unset($GLOBALS['_paused_plugins']);
    }

    $wprs_test_caps = $spec['caps'] ?? [];
    $wprs_admin_url_base = $spec['admin_url'] ?? 'http://127.0.0.1:8889/wp-admin/';
    $wprs_active_plugins_override = array_key_exists('active_plugins', $spec) ? $spec['active_plugins'] : null;

    // Ensure a logged-in user exists so current_user_can invokes user_has_cap.
    wp_set_current_user(1);

    $tmp_dir = null;
    $orig_plugin_paths = $GLOBALS['wp_plugin_paths'] ?? [];
    if (!empty($spec['files'])) {
        $tmp_dir = sys_get_temp_dir() . '/wprs-plugin-api-php-' . getmypid() . '-' . uniqid('', true);
        mkdir($tmp_dir, 0777, true);
        foreach ($spec['files'] as $rel => $content) {
            $full = $tmp_dir . '/' . $rel;
            $parent = dirname($full);
            if (!is_dir($parent)) {
                mkdir($parent, 0777, true);
            }
            file_put_contents($full, $content);
        }
        $GLOBALS['wp_plugin_paths'][WP_PLUGIN_DIR] = wp_normalize_path($tmp_dir);
    }

    $added_actions = [];
    $expected = [];
    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;
        if ('set_ctx' === $fn) {
            $ctx = $op[1];
            if (array_key_exists('pagenow', $ctx)) {
                $GLOBALS['pagenow'] = $ctx['pagenow'];
            }
            if (array_key_exists('typenow', $ctx)) {
                $GLOBALS['typenow'] = $ctx['typenow'];
            }
            if (array_key_exists('plugin_page', $ctx)) {
                if (null === $ctx['plugin_page']) {
                    unset($GLOBALS['plugin_page']);
                } else {
                    $GLOBALS['plugin_page'] = $ctx['plugin_page'];
                }
            }
            if (array_key_exists('parent_file', $ctx)) {
                $GLOBALS['parent_file'] = $ctx['parent_file'];
            }
            if (array_key_exists('title', $ctx)) {
                $GLOBALS['title'] = $ctx['title'];
            }
            if (array_key_exists('get_page', $ctx)) {
                if (null === $ctx['get_page']) {
                    unset($_GET['page']);
                } else {
                    $_GET['page'] = $ctx['get_page'];
                }
            }
            if (array_key_exists('caps', $ctx)) {
                $wprs_test_caps = $ctx['caps'];
            }
            if (array_key_exists('wp_menu_nopriv', $ctx)) {
                $GLOBALS['_wp_menu_nopriv'] = $ctx['wp_menu_nopriv'];
            }
            if (array_key_exists('wp_submenu_nopriv', $ctx)) {
                $GLOBALS['_wp_submenu_nopriv'] = $ctx['wp_submenu_nopriv'];
            }
            if (array_key_exists('new_allowed_options', $ctx)) {
                $GLOBALS['new_allowed_options'] = $ctx['new_allowed_options'];
            }
            $res = null;
        } elseif ('dump_menu' === $fn) {
            $res = [
                'menu' => $GLOBALS['menu'],
                'submenu' => $GLOBALS['submenu'],
                'admin_page_hooks' => $GLOBALS['admin_page_hooks'],
                'registered_pages' => $GLOBALS['_registered_pages'],
                'parent_pages' => $GLOBALS['_parent_pages'],
            ];
        } elseif ('dump_allowed_options' === $fn) {
            $res = $GLOBALS['allowed_options'];
        } elseif ('menu_page_url' === $fn) {
            $display = $op[2] ?? true;
            ob_start();
            $url = menu_page_url($op[1], $display);
            $out = ob_get_clean();
            $res = [$url, $out];
        } elseif ('get_admin_page_parent' === $fn) {
            $r = get_admin_page_parent($op[1] ?? '');
            $res = [$r, $GLOBALS['parent_file']];
        } elseif ('get_plugin_data' === $fn) {
            $rel = $op[1];
            $full = null !== $tmp_dir ? ($tmp_dir . '/' . $rel) : $rel;
            // Temporarily register tmp_dir as wp_plugin_paths mapping if needed for TextDomain slug fallback
            $res = get_plugin_data($full, $op[2] ?? true, $op[3] ?? false);
        } elseif ('add_allowed_options' === $fn || 'remove_allowed_options' === $fn) {
            if (isset($op[2]) && null !== $op[2] && '' !== $op[2]) {
                $res = $fn($op[1], $op[2]);
            } else {
                $res = $fn($op[1]);
            }
        } elseif ('_sort_uname_callback' === $fn) {
            $cmp = _sort_uname_callback($op[1], $op[2]);
            $res = $cmp < 0 ? -1 : ($cmp > 0 ? 1 : 0);
        } else {
            $call_args = array_slice($op, 1);
            $res = $fn(...$call_args);
            if (in_array($fn, [
                'add_menu_page', 'add_submenu_page', 'add_management_page', 'add_options_page',
                'add_theme_page', 'add_plugins_page', 'add_users_page', 'add_dashboard_page',
                'add_posts_page', 'add_media_page', 'add_links_page', 'add_pages_page', 'add_comments_page',
            ], true) && is_string($res) && '' !== $res) {
                $added_actions[] = $res;
            }
        }
        $expected[] = wprs_plugin_wire($res);
    }

    foreach ($added_actions as $hook) {
        remove_all_actions($hook);
    }
    $GLOBALS['wp_plugin_paths'] = $orig_plugin_paths;
    if (null !== $tmp_dir) {
        wprs_plugin_rmdir_recursive($tmp_dir);
    }

    $case['expected'] = $expected;
}
unset($case);

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-admin/includes/plugin.php::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
