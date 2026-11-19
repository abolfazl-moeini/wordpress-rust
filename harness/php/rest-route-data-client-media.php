<?php
// Loaded only by WP-CLI against the disposable native reference site. Dumps
// the routes WP_REST_Attachments_Controller::register_routes adds only when
// wp_is_client_side_media_processing_enabled() is true (a localhost Host or
// is_ssl()): WP_REST_Server::get_data_for_route() in view context, without
// `_links`, as in harness/php/rest-route-data.php. The output is committed as
// wp-includes/wprs-rest/data/route-data-client-media.json; the localhost REST
// index HTTP cases re-verify it against the oracle.
//
// Regenerate: wp eval-file harness/php/rest-route-data-client-media.php \
//   > wp-includes/wprs-rest/data/route-data-client-media.json
$_SERVER['HTTP_HOST'] = 'localhost';
if (!wp_is_client_side_media_processing_enabled()) { throw new RuntimeException('Client-side media processing is not enabled'); }
$server = rest_get_server();
$out = ['reference_version' => get_bloginfo('version'), 'after' => '/wp/v2/media/(?P<id>[\d]+)/edit', 'routes' => []];
$names = ['/wp/v2/media/(?P<id>[\d]+)/sideload', '/wp/v2/media/(?P<id>[\d]+)/finalize'];
$routes = $server->get_routes();
$order = array_keys($routes);
if (array_slice($order, array_search($out['after'], $order, true) + 1, 2) !== $names) { throw new RuntimeException('Unexpected route order'); }
foreach ($names as $route) {
    $data = $server->get_data_for_route($route, $routes[$route], 'view');
    unset($data['_links']);
    $out['routes'][] = ['route' => $route, 'methods' => array_keys($routes[$route][0]['methods']), 'data' => $data];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
