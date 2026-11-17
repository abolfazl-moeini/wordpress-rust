<?php
// Loaded only by WP-CLI against the disposable native reference site (en_US,
// no plugins). Dumps the publicly visible description of every default REST
// route: WP_REST_Server::get_data_for_route() in view context, in get_routes()
// order, without the per-request `_links` (wprs builds those with rest_url()).
// The output is committed as wp-includes/wprs-rest/data/route-data.json; the
// REST index and namespace index HTTP cases re-verify it against the oracle.
//
// Regenerate: harness/native's wp() helper, or
//   wp eval-file harness/php/rest-route-data.php > wp-includes/wprs-rest/data/route-data.json
$server = rest_get_server();
$out = ['reference_version' => get_bloginfo('version'), 'namespaces' => $server->get_namespaces(), 'routes' => []];
foreach ($server->get_routes() as $route => $callbacks) {
    $data = $server->get_data_for_route($route, $callbacks, 'view');
    if (null === $data) {
        continue;
    }
    unset($data['_links']);
    $out['routes'][] = ['route' => $route, 'data' => $data];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
