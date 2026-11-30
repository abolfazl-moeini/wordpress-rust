<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $feed = new SimplePie\SimplePie();
    $feed->enable_cache(false);
    $feed->set_raw_data($case['input']['xml']);
    if (!$feed->init()) {
        throw new RuntimeException($feed->error());
    }
    $case['expected'] = [$feed->get_latitude(), $feed->get_longitude()];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/SimplePie.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
