<?php
// Loaded only by WP-CLI against the disposable native reference site (en_US,
// no plugins). Dumps the /wp/v2/view-config responses for every REST post
// type and taxonomy, and one generic response for any other kind (whose
// `kind` and `name` the server substitutes). The configurations depend only
// on registrations and translations, not on site data. The output is
// committed as wp-includes/wprs-rest/data/view-config.json; the
// site-editor:*view-config* cases re-verify it through REST responses.
//
// Regenerate:
//   wp eval-file harness/php/view-config-data.php > wp-includes/wprs-rest/data/view-config.json
wp_set_current_user(1);
$server = rest_get_server();
$fetch = static function ($kind, $name) use ($server) {
    $request = new WP_REST_Request('GET', '/wp/v2/view-config');
    $request->set_param('kind', $kind);
    $request->set_param('name', $name);
    $response = $server->dispatch($request);
    if ($response->get_status() !== 200) {
        throw new RuntimeException("view-config $kind/$name failed");
    }
    return $server->response_to_data($response, false);
};
$out = ['reference_version' => get_bloginfo('version'), 'entities' => [], 'generic' => $fetch('wprsGenericKind', 'wprs-generic-name')];
foreach (get_post_types(['show_in_rest' => true]) as $name) {
    $out['entities'][] = ['kind' => 'postType', 'name' => $name, 'response' => $fetch('postType', $name)];
}
foreach (get_taxonomies(['show_in_rest' => true]) as $name) {
    $out['entities'][] = ['kind' => 'taxonomy', 'name' => $name, 'response' => $fetch('taxonomy', $name)];
}
echo wp_json_encode($out, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
