<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
$registry = new SimplePie\Registry();
foreach ($cases as &$case) {
    $input = $case['input'];
    $uri = match ($input['uri']) {
        'remote' => 'http://127.0.0.1/feed',
        'file' => __FILE__,
        'directory' => __DIR__,
        'missing' => __FILE__ . '/missing',
    };
    $response = new SimplePie\HTTP\RawTextResponse($input['body'], $uri);
    if ($input['content_type'] !== null) {
        $response = $response->with_header('content-type', $input['content_type']);
    }
    $locator = $registry->create(SimplePie\Locator::class, [SimplePie\File::fromResponse($response)]);
    $case['expected'] = [
        'default' => $locator->is_feed($response),
        'include_html' => $locator->is_feed($response, true),
    ];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/Locator.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
