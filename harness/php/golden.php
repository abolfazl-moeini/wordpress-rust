<?php
// Test oracle only. Uses the real pinned WordPress function, never hand-coded output.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$output = [];
foreach ($inputs['cases'] as $case) {
    $value = match ($inputs['function']) {
        'absint' => absint($case['input']),
        'wp_validate_boolean' => wp_validate_boolean($case['input']),
        default => throw new RuntimeException('Unknown golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => $value];
}
file_put_contents($args[1], wp_json_encode(['reference_version' => get_bloginfo('version'), 'function' => $inputs['function'], 'reference' => match ($inputs['function']) { 'absint' => 'wp-includes/load.php::absint', 'wp_validate_boolean' => 'wp-includes/functions.php::wp_validate_boolean' }, 'cases' => $output], JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " golden vectors generated\n";
