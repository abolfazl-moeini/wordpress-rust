<?php
// Loaded only by WP-CLI against the disposable native reference site (en_US,
// no plugins). Dumps the `schema` that WP_REST_Server::get_data_for_route()
// adds in the `help` context (OPTIONS requests) for every default REST route
// that registers one, in get_routes() order. The REST API root URL in schema
// links is replaced by {{rest_url}} (wprs fills it with rest_url()). The
// output is committed as wp-includes/wprs-rest/data/route-schemas.json; the
// OPTIONS cases and the block editor preload re-verify it against the oracle.
//
// Regenerate:
//   wp eval-file harness/php/rest-route-schemas.php > wp-includes/wprs-rest/data/route-schemas.json
$server = rest_get_server();
$root = rest_url();
$out = ['reference_version' => get_bloginfo('version'), 'schemas' => []];
$replace = static function ($value) use (&$replace, $root) {
    if (is_array($value)) {
        foreach ($value as $key => $item) {
            $value[$key] = $replace($item);
        }
        return $value;
    }
    if (is_string($value) && str_starts_with($value, $root)) {
        return '{{rest_url}}' . substr($value, strlen($root));
    }
    return $value;
};
foreach ($server->get_routes() as $route => $callbacks) {
    $options = $server->get_route_options($route);
    if (!isset($options['schema'])) {
        continue;
    }
    $out['schemas'][] = ['route' => $route, 'schema' => $replace(call_user_func($options['schema']))];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
