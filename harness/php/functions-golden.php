<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Calls the real pinned context-free functions.php helpers.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
// wp_is_uuid() raises _doing_it_wrong for a version other than 4; keep its notice out of the output.
add_filter('doing_it_wrong_trigger_error', '__return_false');
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $text = isset($in['hex']) ? hex2bin($in['hex']) : null;
    $scalar = static fn($v) => is_array($v) ? hex2bin($v['hex']) : $v;
    $value = match ($function) {
        'is_serialized' => is_serialized($text, $in['strict']),
        'is_serialized_string', 'bool_from_yn', 'wp_is_stream', 'path_is_absolute' => $function($text),
        'wp_normalize_path' => wprs_url_transport(wp_normalize_path($text)),
        'path_join' => wprs_url_transport(path_join(hex2bin($in['base']), $text)),
        'validate_file' => validate_file($text, array_map('hex2bin', $in['allowed'])),
        'wp_is_uuid' => wp_is_uuid($text, $scalar($in['version'])),
        'get_status_header_desc' => get_status_header_desc($scalar($in['code'])),
        default => throw new RuntimeException('Unknown functions.php golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/functions.php::' . $function, 'cases' => $output]);
