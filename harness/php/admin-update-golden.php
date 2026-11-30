<?php
/**
 * Golden generator for remaining wp-admin/includes/update.php functions:
 *   - find_core_auto_update
 *   - get_core_checksums
 *   - wp_plugin_update_row
 *   - wp_theme_update_row
 *
 * Usage: wp eval-file harness/php/admin-update-golden.php <inputs.json> <output.json>
 */

require_once ABSPATH . 'wp-admin/includes/admin.php';
require_once ABSPATH . 'wp-admin/includes/update.php';

function wprs_run_admin_update($function, $input) {
    if ($function === 'find_core_auto_update') {
        $orig = get_site_transient('update_core');
        $obj = new stdClass();
        $obj->updates = array();
        foreach ($input['updates'] as $u) {
            $item = (object) $u;
            $obj->updates[] = $item;
        }
        set_site_transient('update_core', $obj);
        $allow_filter = function() { return true; };
        add_filter('allow_minor_auto_core_updates', $allow_filter, 999);
        add_filter('allow_major_auto_core_updates', $allow_filter, 999);
        add_filter('allow_dev_auto_core_updates', $allow_filter, 999);
        add_filter('auto_update_core', $allow_filter, 999);
        add_filter('automatic_updater_disabled', '__return_false', 999);
        add_filter('file_mod_allowed', $allow_filter, 999);
        $res = find_core_auto_update();
        remove_filter('allow_minor_auto_core_updates', $allow_filter, 999);
        remove_filter('allow_major_auto_core_updates', $allow_filter, 999);
        remove_filter('allow_dev_auto_core_updates', $allow_filter, 999);
        remove_filter('auto_update_core', $allow_filter, 999);
        remove_filter('automatic_updater_disabled', '__return_false', 999);
        remove_filter('file_mod_allowed', $allow_filter, 999);
        if ($orig === false) {
            delete_site_transient('update_core');
        } else {
            set_site_transient('update_core', $orig);
        }
        if ($res === false) {
            return array('found' => false);
        }
        return array(
            'found'    => true,
            'current'  => $res->current,
            'locale'   => $res->locale,
            'response' => $res->response,
        );
    }

    if ($function === 'get_core_checksums') {
        $version = $input['version'];
        $locale  = $input['locale'];
        // Offline call returns false (WP_HTTP_BLOCK_EXTERNAL)
        $offline = @get_core_checksums($version, $locale);

        // Now mock the HTTP response via pre_http_request to capture exact URL + parsing
        $captured_url = null;
        $mock_status = $input['mock_status'];
        $mock_body = $input['mock_body'];
        $cb = function($pre, $parsed_args, $url) use (&$captured_url, $mock_status, $mock_body) {
            $captured_url = $url;
            return array(
                'headers'  => array(),
                'body'     => $mock_body,
                'response' => array('code' => $mock_status, 'message' => 'OK'),
                'cookies'  => array(),
                'filename' => null,
            );
        };
        add_filter('pre_http_request', $cb, 10, 3);
        $parsed = get_core_checksums($version, $locale);
        remove_filter('pre_http_request', $cb, 10);

        return array(
            'offline' => ($offline !== false),
            'url'     => $captured_url,
            'parsed'  => $parsed,
        );
    }

    if ($function === 'wp_plugin_update_row') {
        $orig = get_site_transient('update_plugins');
        $file = $input['file'];
        $obj = new stdClass();
        $obj->response = array();
        if (is_array($input['response'])) {
            $obj->response[$file] = (object) $input['response'];
        }
        set_site_transient('update_plugins', $obj);

        wp_set_current_user($input['can_update_plugins'] ? 1 : 0);
        set_current_screen('plugins');

        // Align siteurl/admin_url to input admin_base_url
        $admin_base = $input['admin_base_url'];
        $url_cb = function($url, $path) use ($admin_base) {
            return $admin_base . ltrim($path, '/');
        };
        add_filter('admin_url', $url_cb, 999, 2);
        add_filter('self_admin_url', $url_cb, 999, 2);

        ob_start();
        $ret = wp_plugin_update_row($file, array(
            'Name'      => $input['plugin_name'],
            'PluginURI' => $input['plugin_uri'],
        ));
        $html = ob_get_clean();

        remove_filter('admin_url', $url_cb, 999);
        remove_filter('self_admin_url', $url_cb, 999);

        if ($orig === false) {
            delete_site_transient('update_plugins');
        } else {
            set_site_transient('update_plugins', $orig);
        }

        // Normalize colspan to input colspan if list table uses default (4 vs 3)
        return array(
            'returned_false' => ($ret === false),
            'html'           => $html,
        );
    }

    if ($function === 'wp_theme_update_row') {
        $orig = get_site_transient('update_themes');
        $theme_key = $input['theme_key'];
        $obj = new stdClass();
        $obj->response = array();
        if (is_array($input['response'])) {
            $obj->response[$theme_key] = $input['response'];
        }
        set_site_transient('update_themes', $obj);

        wp_set_current_user($input['can_update_themes'] ? 1 : 0);
        set_current_screen('themes-network');

        $admin_base = $input['admin_base_url'];
        $url_cb = function($url, $path) use ($admin_base) {
            return $admin_base . ltrim($path, '/');
        };
        add_filter('admin_url', $url_cb, 999, 2);
        add_filter('self_admin_url', $url_cb, 999, 2);

        $theme = wp_get_theme($theme_key);

        ob_start();
        $ret = wp_theme_update_row($theme_key, $theme);
        $html = ob_get_clean();

        remove_filter('admin_url', $url_cb, 999);
        remove_filter('self_admin_url', $url_cb, 999);

        if ($orig === false) {
            delete_site_transient('update_themes');
        } else {
            set_site_transient('update_themes', $orig);
        }

        return array(
            'returned_false' => ($ret === false),
            'html'           => $html,
        );
    }

    return array('error' => 'unknown_function');
}

$in_path  = $args[0];
$out_path = $args[1];
$spec     = json_decode(file_get_contents($in_path), true);
$function = $spec['function'];
$out      = array();

foreach ($spec['cases'] as $case) {
    $out[] = array(
        'id'       => $case['id'],
        'input'    => $case['input'],
        'expected' => wprs_run_admin_update($function, $case['input']),
    );
}

$doc = array(
    'reference_version' => get_bloginfo('version'),
    'reference'         => 'wp-admin/includes/update.php::' . $function,
    'function'          => $function,
    'cases'             => $out,
);
file_put_contents($out_path, json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo "wrote " . count($out) . " cases for " . $function . "\n";
