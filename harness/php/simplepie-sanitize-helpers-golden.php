<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
$sanitize = new SimplePie\Sanitize();
$preprocess = new ReflectionMethod($sanitize, 'preprocess');
foreach ($cases as &$case) {
    $input = $case['input'];
    $sanitize->encode_instead_of_strip($input['encode']);
    $case['expected'] = [
        'document' => bin2hex($preprocess->invoke($sanitize, $input['html'], $input['type'])),
        'replacement' => bin2hex($sanitize->do_strip_htmltags($input['captures'])),
    ];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/Sanitize.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
