<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
$registry = new SimplePie\Registry();
foreach ($cases as &$case) {
    $encodings = SimplePie\Misc::xml_encoding(hex2bin($case['input']['xml']), $registry);
    $case['expected'] = array_map('bin2hex', $encodings);
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/Misc.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
