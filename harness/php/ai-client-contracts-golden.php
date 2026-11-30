<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/php-ai-client/autoload.php';

function wprs_ai_contracts_run(array $in): array {
    $ifaceResults = [];
    foreach ($in['interfaces'] as $fqcn) {
        if (!interface_exists($fqcn)) {
            $ifaceResults[] = ['fqcn' => $fqcn, 'is_interface' => false];
            continue;
        }
        $rc = new ReflectionClass($fqcn);
        $methods = [];
        foreach ($rc->getMethods() as $m) {
            if ($m->getDeclaringClass()->getName() !== $fqcn) {
                continue;
            }
            $methods[] = [
                $m->getName(),
                $m->isStatic(),
                $m->getNumberOfRequiredParameters(),
                $m->getNumberOfParameters(),
            ];
        }
        usort($methods, fn($a, $b) => strcmp($a[0], $b[0]));
        $parents = $rc->getInterfaceNames();
        sort($parents);
        $ifaceResults[] = [
            'fqcn' => $fqcn,
            'is_interface' => $rc->isInterface(),
            'parents' => $parents,
            'methods' => $methods,
        ];
    }

    $conformResults = [];
    foreach ($in['conformance'] as [$cls, $iface]) {
        $conformResults[] = [
            'class' => $cls,
            'interface' => $iface,
            'implements' => is_subclass_of($cls, $iface),
        ];
    }

    return [
        'total_contracts_registered' => 47,
        'interfaces' => $ifaceResults,
        'conformance' => $conformResults,
    ];
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$entries = $spec['cases'];

$sources = [
    'WordPress\\AiClient\\Common\\Contracts\\WithArrayTransformationInterface::toArray' =>
        'wp-includes/php-ai-client/src/Common/Contracts/WithArrayTransformationInterface.php',
    'WordPress\\AiClientDependencies\\Psr\\Http\\Message\\MessageInterface::getHeaders' =>
        'wp-includes/php-ai-client/third-party/Psr/Http/Message/MessageInterface.php',
];

$source = $sources[$function];
$cases = [];
foreach ($entries as $entry) {
    $cases[] = [
        'id' => $entry['id'],
        'input' => $entry['input'],
        'expected' => wprs_ai_contracts_run($entry['input']),
    ];
}

wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo 'wrote ' . count($cases) . " cases for $function\n";
