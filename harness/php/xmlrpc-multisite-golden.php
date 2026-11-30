<?php
/**
 * Golden generator for wp_xmlrpc_server::_multisite_getUsersBlogs.
 *
 * Usage: wp eval-file harness/php/xmlrpc-multisite-golden.php <inputs.json> <output.json>
 */

require_once ABSPATH . WPINC . '/class-IXR.php';
require_once ABSPATH . WPINC . '/class-wp-xmlrpc-server.php';
require_once ABSPATH . WPINC . '/class-wp-site.php';
if (!function_exists('get_site')) {
    require_once ABSPATH . WPINC . '/ms-site.php';
}

class Wprs_Test_Multisite_Xmlrpc_Server extends wp_xmlrpc_server {
    public $mock_blogs = array();
    public $mock_error = null;

    public function __construct() {
        // Avoid invoking IXR_Server constructor I/O.
    }

    public function wp_getUsersBlogs($args) {
        if ($this->mock_error !== null) {
            return $this->mock_error;
        }
        return $this->mock_blogs;
    }
}

function wprs_run_multisite_get_users_blogs($input) {
    $site = new WP_Site((object) array(
        'blog_id' => 1,
        'domain'  => $input['domain'],
        'path'    => $input['site_path'],
    ));
    $filter = function () use ($site) {
        return $site;
    };
    add_filter('get_site', $filter, 999);
    // Ensure WP_Site::get_instance(1) won't bail before the filter runs by priming cache.
    wp_cache_set(1, $site, 'sites');

    $old_host = isset($_SERVER['HTTP_HOST']) ? $_SERVER['HTTP_HOST'] : null;
    $old_uri  = isset($_SERVER['REQUEST_URI']) ? $_SERVER['REQUEST_URI'] : null;
    $_SERVER['HTTP_HOST']   = $input['http_host'];
    $_SERVER['REQUEST_URI'] = $input['request_uri'];

    $srv = new Wprs_Test_Multisite_Xmlrpc_Server();
    if (isset($input['ixr_error'])) {
        $srv->mock_error = new IXR_Error($input['ixr_error']['code'], $input['ixr_error']['message']);
    } else {
        $srv->mock_blogs = $input['blogs'];
    }

    // Invoke via wp_xmlrpc_server::__call -> _multisite_getUsersBlogs
    $res = $srv->_multisite_getUsersBlogs(array(1, 'user', 'pass'));

    remove_filter('get_site', $filter, 999);
    wp_cache_delete(1, 'sites');
    if ($old_host === null) unset($_SERVER['HTTP_HOST']); else $_SERVER['HTTP_HOST'] = $old_host;
    if ($old_uri === null) unset($_SERVER['REQUEST_URI']); else $_SERVER['REQUEST_URI'] = $old_uri;

    if ($res instanceof IXR_Error) {
        return array(
            'error' => array(
                'code'    => $res->code,
                'message' => $res->message,
            ),
        );
    }
    return array('blogs' => $res);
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
        'expected' => wprs_run_multisite_get_users_blogs($case['input']),
    );
}

$doc = array(
    'reference_version' => get_bloginfo('version'),
    'reference'         => 'wp-includes/class-wp-xmlrpc-server.php::' . $function,
    'function'          => $function,
    'cases'             => $out,
);
file_put_contents($out_path, json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo "wrote " . count($out) . " cases for " . $function . "\n";
