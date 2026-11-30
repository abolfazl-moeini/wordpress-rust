<?php
/**
 * Golden generator for WP_REST_Pattern_Directory_Controller::get_items
 * (`GET /wp/v2/pattern-directory/patterns`).
 *
 * Usage: wp eval-file harness/php/rest-pattern-directory-golden.php <inputs.json> <output.json>
 */

function wprs_run_pattern_dir($input) {
    wp_set_current_user(1);
    $req = new WP_REST_Request('GET', '/wp/v2/pattern-directory/patterns');
    foreach ($input['params'] as $k => $v) {
        $req->set_param($k, $v);
    }

    // Compute transient key using controller's real protected get_transient_key()
    $ctrl = new WP_REST_Pattern_Directory_Controller();
    $valid = array(
        'offset' => true, 'order' => true, 'orderby' => true,
        'page' => true, 'per_page' => true, 'search' => true, 'slug' => true,
    );
    // Apply route defaults via server matching just like dispatch()
    $srv = rest_get_server();
    $resp = $srv->dispatch($req);
    $data = $resp->get_data();

    $qargs = array_intersect_key($req->get_params(), $valid);
    $qargs['locale'] = get_user_locale();
    $qargs['wp-version'] = wp_get_wp_version();
    $qargs['pattern-categories'] = $req['category'] ?? false;
    $qargs['pattern-keywords'] = $req['keyword'] ?? false;
    $qargs = array_filter($qargs);
    $rm = new ReflectionMethod($ctrl, 'get_transient_key');
    $rm->setAccessible(true);
    $tkey = $rm->invoke($ctrl, $qargs);

    // Clean up the 5s site transient we just wrote.
    delete_site_transient($tkey);

    return array(
        'status'        => $resp->get_status(),
        'code'          => is_array($data) && isset($data['code']) ? $data['code'] : null,
        'message'       => is_array($data) && isset($data['message']) ? $data['message'] : null,
        'transient_key' => $tkey,
    );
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
        'expected' => wprs_run_pattern_dir($case['input']),
    );
}

$doc = array(
    'reference_version' => get_bloginfo('version'),
    'reference'         => 'wp-includes/rest-api/endpoints/class-wp-rest-pattern-directory-controller.php::' . $function,
    'function'          => $function,
    'cases'             => $out,
);
file_put_contents($out_path, json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo "wrote " . count($out) . " cases for " . $function . "\n";
