<?php
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$saved = $GLOBALS['wp_filter'];
$output = [];
try {
    foreach ($programs as $i => $program) {
        $GLOBALS['wp_filter'] = [];
        add_filter('wp_default_autoload_value', 'wp_filter_default_autoload_value_via_option_size', 5, 4);
        $calls = [];
        add_filter('all', static function ($hook, ...$args) use (&$calls) {
            if ($hook === 'wp_default_autoload_value' || $hook === 'wp_max_autoloaded_option_size') {
                // Compare full byte payloads separately in direct result/size tests;
                // do not duplicate 150KB strings in every hook observation.
                $calls[] = ['hook' => $hook, 'value' => $args[0], 'option' => $args[1]];
            }
        }, 10, PHP_INT_MAX);
        foreach ($program['hooks'] as $definition) {
            add_filter($definition['hook'], static fn($value) => $definition['return'], $definition['priority'] ?? 10);
        }
        $result = wp_determine_option_autoload_value('subject', $program['value'], $program['stored'], $program['autoload']);
        $direct = wp_filter_default_autoload_value_via_option_size($program['autoload'], 'subject', $program['value'], $program['stored']);
        $output[] = ['id' => sprintf('autoload:%04d', $i), 'input' => $program,
            'expected' => ['result' => $result, 'direct' => $direct, 'calls' => $calls]];
    }
} finally { $GLOBALS['wp_filter'] = $saved; }
file_put_contents($args[1], wp_json_encode(['reference_version' => $version, 'source' => 'wp-includes/option.php',
    'cases' => $output], JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " autoload oracle programs generated\n";
