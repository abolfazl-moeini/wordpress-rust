<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

function wprs_simplepie_nullable_hex(?string $value): ?string {
    return $value === null ? null : bin2hex($value);
}

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $input = $case['input'];
    $feed = new SimplePie\SimplePie();
    $feed->enable_cache(false);
    $feed->set_raw_data($input['xml']);
    if (!$feed->init()) {
        throw new RuntimeException($feed->error());
    }
    if ($input['content_language'] !== null) {
        $feed->data['headers']['content-language'] = $input['content_language'];
    }
    $case['expected'] = [
        'title' => wprs_simplepie_nullable_hex($feed->get_title()),
        'language' => wprs_simplepie_nullable_hex($feed->get_language()),
        'image_title' => wprs_simplepie_nullable_hex($feed->get_image_title()),
        'width' => $feed->get_image_width(),
        'height' => $feed->get_image_height(),
        'initial_encoding' => $feed->get_encoding(),
    ];
    $feed->set_output_encoding($input['encoding']);
    $case['expected']['encoding'] = $feed->get_encoding();
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/SimplePie.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
