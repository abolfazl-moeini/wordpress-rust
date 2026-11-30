<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

class Wprs_Sp_Sub_Author extends SimplePie\Author {}

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $input = $case['input'];
    $registry = new SimplePie\Registry();
    if ($input['custom']) {
        $registry->register(SimplePie\Author::class, Wprs_Sp_Sub_Author::class);
    }
    $parameters = match ($input['type']) {
        'Item' => [new SimplePie\SimplePie(), []],
        'Source' => [new SimplePie\Item(new SimplePie\SimplePie(), []), []],
        default => [],
    };
    $object = $registry->create('SimplePie\\' . $input['type'], $parameters);
    $property = new ReflectionProperty($object, 'registry');
    $injected = $property->getValue($object);
    $case['expected'] = [
        'class' => get_class($object),
        'registry' => get_class($injected),
        'author' => $injected->get_class(SimplePie\Author::class),
    ];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/RegistryAware.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
