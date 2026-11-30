<?php
/**
 * Golden generator for wp_ajax_press_this_save_post,
 * wp_ajax_press_this_add_category, and
 * WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax.
 *
 * Usage: wp eval-file harness/php/admin-ajax-misc-golden.php <inputs.json> <output.json>
 */

if (!defined('DOING_AJAX')) {
    define('DOING_AJAX', true);
}
require_once ABSPATH . 'wp-admin/includes/plugin.php';
require_once ABSPATH . 'wp-admin/includes/ajax-actions.php';

class Wprs_Ajax_Die_Exception extends Exception {
    public $message_text;
    public $args;
    public function __construct($message, $args = array()) {
        $this->message_text = $message;
        $this->args = $args;
        parent::__construct((string) $message);
    }
}

add_filter('wp_die_ajax_handler', function () {
    return function ($message, $title = '', $args = array()) {
        throw new Wprs_Ajax_Die_Exception($message, $args);
    };
});
add_filter('deprecated_function_trigger_error', '__return_false');

function wprs_run_ajax_misc($function, $input) {
    wp_set_current_user(1);
    $old_post = $_POST;
    $old_req  = $_REQUEST;
    $_POST    = array();
    $_REQUEST = array();

    ob_start();
    $die_ex = null;
    try {
        if ($function === 'wp_ajax_press_this_save_post') {
            wp_ajax_press_this_save_post();
        } elseif ($function === 'wp_ajax_press_this_add_category') {
            wp_ajax_press_this_add_category();
        } elseif ($function === 'WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax') {
            $nonce = !empty($input['valid_nonce']) ? wp_create_nonce('updates') : 'badnonce';
            $_POST['_ajax_nonce']    = $nonce;
            $_REQUEST['_ajax_nonce'] = $nonce;
            if (array_key_exists('slug', $input)) {
                $_POST['slug'] = wp_slash($input['slug']);
            }
            WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax();
        } else {
            throw new RuntimeException('Unknown function: ' . $function);
        }
    } catch (Wprs_Ajax_Die_Exception $e) {
        $die_ex = $e;
    }
    $out = ob_get_clean();
    $_POST    = $old_post;
    $_REQUEST = $old_req;

    if ($out !== '') {
        $decoded = json_decode($out, true);
        if (is_array($decoded)) {
            return $decoded;
        }
    }
    return array(
        'die'    => $die_ex ? (string) $die_ex->message_text : '',
        'status' => ($die_ex && isset($die_ex->args['response'])) ? (int) $die_ex->args['response'] : 200,
    );
}

$sources = array(
    'wp_ajax_press_this_save_post'                                  => 'wp-includes/deprecated.php',
    'wp_ajax_press_this_add_category'                               => 'wp-includes/deprecated.php',
    'WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax' => 'wp-includes/class-wp-plugin-dependencies.php',
);

$in_path  = $args[0];
$out_path = $args[1];
$spec     = json_decode(file_get_contents($in_path), true);
$function = $spec['function'];
$out      = array();

foreach ($spec['cases'] as $case) {
    $out[] = array(
        'id'       => $case['id'],
        'input'    => $case['input'],
        'expected' => wprs_run_ajax_misc($function, $case['input']),
    );
}

$doc = array(
    'reference_version' => get_bloginfo('version'),
    'reference'         => $sources[$function] . '::' . $function,
    'function'          => $function,
    'cases'             => $out,
);
file_put_contents($out_path, json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo "wrote " . count($out) . " cases for " . $function . "\n";
