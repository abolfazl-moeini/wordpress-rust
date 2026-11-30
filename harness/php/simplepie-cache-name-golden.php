<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $input = $case['input'];
    $feed = new SimplePie\SimplePie();
    if ($input['api'] === 'function') {
        $feed->set_cache_name_function($input['callback']);
    } elseif ($input['api'] === 'interface') {
        $feed->set_cache_namefilter(new SimplePie\Cache\CallableNameFilter($input['callback']));
    }
    $feed->force_feed($input['force']);
    try {
        $name = $feed->get_cache_filename(hex2bin($input['name']['hex']));
        $case['expected'] = ['bytes' => bin2hex($name)];
    } catch (Throwable $error) {
        $case['expected'] = ['thrown' => [get_class($error), $error->getMessage()]];
    }
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/SimplePie.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
