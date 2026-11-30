<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $iri = new SimplePie\IRI($case['input']['iri']);
    $before = $iri->get_iri();
    $iri->__destruct();
    $case['expected'] = [
        'before' => wprs_url_transport($before),
        'after' => wprs_url_transport($iri->get_iri()),
    ];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/IRI.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
