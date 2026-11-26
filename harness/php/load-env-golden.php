<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Replays the load.php request-environment helpers on a
// given $_SERVER / $_GET, restoring both afterwards.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$saved_server = $_SERVER;
$saved_get = $_GET;
$saved_self = $GLOBALS['PHP_SELF'] ?? null;
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $_SERVER = $in['server'] ?? [];
    switch ($function) {
        case 'wp_fix_server_vars':
            @wp_fix_server_vars();
            $value = [wprs_url_transport($_SERVER), wprs_url_transport($GLOBALS['PHP_SELF'])];
            break;
        case 'wp_populate_basic_auth_from_authorization_header':
            wp_populate_basic_auth_from_authorization_header();
            $value = wprs_url_transport($_SERVER);
            break;
        case 'is_ssl': $value = is_ssl(); break;
        case 'wp_is_json_request': $value = wp_is_json_request(); break;
        case 'wp_is_xml_request': $value = wp_is_xml_request(); break;
        case 'wp_is_json_media_type': $value = wp_is_json_media_type($in['media']); break;
        case 'wp_is_jsonp_request':
            $_GET = $in['get'];
            remove_all_filters('rest_jsonp_enabled');
            if (!$in['enabled']) { add_filter('rest_jsonp_enabled', '__return_false'); }
            $value = wp_is_jsonp_request();
            remove_all_filters('rest_jsonp_enabled');
            break;
    }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
$_SERVER = $saved_server;
$_GET = $saved_get;
$GLOBALS['PHP_SELF'] = $saved_self;
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/load.php::' . $function, 'cases' => $output]);
