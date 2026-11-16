<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Uses the real pinned WordPress function, never hand-coded output.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$output = [];
foreach ($inputs['cases'] as $case) {
    $value = match ($inputs['function']) {
        'sanitize_email', 'is_email' => wprs_email_golden($inputs['function'], $case['input']),
        'absint' => absint($case['input']),
        'wp_validate_boolean' => wp_validate_boolean($case['input']),
        default => throw new RuntimeException('Unknown golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $inputs['function'], 'reference' => match ($inputs['function']) { 'absint' => 'wp-includes/load.php::absint', 'wp_validate_boolean' => 'wp-includes/functions.php::wp_validate_boolean', 'sanitize_email' => 'wp-includes/formatting.php::sanitize_email', 'is_email' => 'wp-includes/formatting.php::is_email' }, 'cases' => $output]);
echo count($output) . " golden vectors generated\n";

function wprs_email_golden(string $function, array $input): array {
    $saved = $GLOBALS['wp_filter'];
    $calls = [];
    try {
        add_filter($function, static function ($value, $original, $context) use (&$calls, $input) {
            $calls[] = [$value, $original, $context];
            return array_key_exists('filter', $input) ? $input['filter'] : $value;
        }, 10, 3);
        $result = $function($input['email']);
        return ['result' => $result, 'calls' => $calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}
