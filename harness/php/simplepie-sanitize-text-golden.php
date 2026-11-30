<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
$registry = new SimplePie\Registry();
$sanitizer = $registry->create(SimplePie\Sanitize::class);
foreach ($cases as &$case) {
    $input = $case['input'];
    $case['expected'] = bin2hex($sanitizer->sanitize(
        hex2bin($input['data']['hex']), $input['type'], $input['base']
    ));
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/Sanitize.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
