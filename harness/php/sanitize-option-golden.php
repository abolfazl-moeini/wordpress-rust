<?php
require_once __DIR__ . "/golden-output.php";
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$saved = $GLOBALS['wp_filter'];
$output = [];
try {
    foreach ($programs as $i => $program) {
        $GLOBALS['wp_filter'] = [];
        if (!empty($program['defaults'])) {
            add_filter('pre_kses', 'wp_pre_kses_less_than');
            add_filter('pre_kses', 'wp_pre_kses_block_attributes', 10, 3);
        }
        $calls = [];
        $escape_calls = [];
        if (!empty($program['observe_escape']) || !empty($program['observe_url'])) {
            add_filter(!empty($program['observe_url']) ? 'clean_url' : 'esc_html', static function (...$args) use (&$escape_calls, $program) {
                $escape_calls[] = $args;
                return array_key_exists('escape_filter', $program) ? $program['escape_filter'] : $args[0];
            }, 10, !empty($program['observe_url']) ? 3 : 2);
        }
        add_filter('sanitize_option_' . $program['name'], static function (...$args) use (&$calls, $program) {
            $calls[] = $args;
            return array_key_exists('filter', $program) ? $program['filter'] : $args[0];
        }, 10, 3);
        $result = sanitize_option($program['name'], $program['value']);
        $expected = ['result' => $result, 'calls' => $calls];
        if (!empty($program['observe_escape']) || !empty($program['observe_url'])) { $expected['escape_calls'] = $escape_calls; }
        $output[] = ['id' => sprintf('sanitize-option:%04d', $i), 'input' => $program,
            'expected' => $expected];
    }
} finally { $GLOBALS['wp_filter'] = $saved; }
wprs_write_golden($args[1], ['reference_version' => $version,
    'source' => 'wp-includes/formatting.php::sanitize_option', 'cases' => $output]);
echo count($output) . " option sanitization oracle programs generated\n";
