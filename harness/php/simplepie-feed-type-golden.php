<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $input = $case['input'];
    $xml = $input['xml'];
    $parser = new SimplePie\Parser();
    if (!$parser->parse($xml, 'UTF-8')) {
        throw new RuntimeException('Fixture XML did not parse: ' . $parser->get_error_string());
    }
    $feed = new SimplePie\SimplePie();
    $feed->data = $parser->get_data();
    $namespace = $input['namespace'];
    $case['expected'] = [
        'type' => $feed->get_type(),
        'stored_type' => $feed->data['type'],
        'feed' => bin2hex(serialize($feed->get_feed_tags($namespace, 'title'))),
        'channel' => bin2hex(serialize($feed->get_channel_tags($namespace, 'title'))),
        'image' => bin2hex(serialize($feed->get_image_tags($namespace, 'title'))),
        'missing' => bin2hex(serialize($feed->get_channel_tags($namespace, 'missing'))),
    ];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/SimplePie.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
