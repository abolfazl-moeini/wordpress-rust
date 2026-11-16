<?php
// Fresh process: observe wp_allowed_protocols' static cache before wp_loaded.
define('ABSPATH', $argv[1] . '/');
define('WPINC', 'wp-includes');
require ABSPATH . WPINC . '/compat.php';
require ABSPATH . WPINC . '/plugin.php';
require ABSPATH . WPINC . '/functions.php';
require __DIR__ . '/golden-output.php';
$program = json_decode(stream_get_contents(STDIN), true, 512, JSON_THROW_ON_ERROR);
$calls = []; $active = false; $replacement = null;
add_filter('kses_allowed_protocols', static function ($protocols) use (&$calls, &$active, &$replacement) {
    $calls[] = wprs_url_transport($protocols);
    return $active ? $replacement : $protocols;
});
$out = [];
foreach ($program as $action) {
    if (array_key_exists('filter', $action)) { $replacement = $action['filter']; $active = true; }
    elseif (isset($action['reset'])) { $active = false; }
    elseif (isset($action['loaded'])) { do_action('wp_loaded'); }
    else { $out[] = ['result' => wprs_url_transport(wp_allowed_protocols()), 'calls' => $calls]; }
}
echo json_encode($out, JSON_THROW_ON_ERROR);
