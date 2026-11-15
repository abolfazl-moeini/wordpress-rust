<?php
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$saved = $GLOBALS['wp_filter'];
$output = [];
try {
    foreach ($programs as $i => $program) {
        $GLOBALS['wp_filter'] = [];
        $calls = [];
        add_filter('sanitize_option_' . $program['name'], static function (...$args) use (&$calls, $program) {
            $calls[] = $args;
            return array_key_exists('filter', $program) ? $program['filter'] : $args[0];
        }, 10, 3);
        $result = sanitize_option($program['name'], $program['value']);
        $output[] = ['id' => sprintf('sanitize-option:%04d', $i), 'input' => $program,
            'expected' => ['result' => $result, 'calls' => $calls]];
    }
} finally { $GLOBALS['wp_filter'] = $saved; }
file_put_contents($args[1], wp_json_encode(['reference_version' => $version,
    'source' => 'wp-includes/formatting.php::sanitize_option', 'cases' => $output],
    JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " option sanitization oracle programs generated\n";
