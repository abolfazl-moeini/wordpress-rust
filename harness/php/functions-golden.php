<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Calls the real pinned context-free functions.php helpers.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
// wp_is_uuid() raises _doing_it_wrong for a version other than 4; keep its notice out of the output.
add_filter('doing_it_wrong_trigger_error', '__return_false');
// wp_check_filetype() inputs name entries of wp_get_mime_types() by position, in the order given.
function wprs_mime_picks(array $picks): array {
    $keys = array_keys(wp_get_mime_types());
    $mimes = [];
    foreach ($picks as $i) { $mimes[$keys[$i]] = wp_get_mime_types()[$keys[$i]]; }
    return $mimes;
}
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
        'wp_get_mime_types', 'wp_get_ext_types' => wprs_url_transport($function()),
        'wp_check_filetype' => wprs_url_transport(wp_check_filetype($text, wprs_mime_picks($in['picks']))),
        'wp_ext2type', 'wp_get_default_extension_for_mime_type', 'human_readable_duration' =>
            wprs_url_transport($function($text)),
        'wp_is_heic_image_mime_type' => wp_is_heic_image_mime_type($text),
        'wp_fuzzy_number_match' => wp_fuzzy_number_match($scalar($in['expected']), $scalar($in['actual']),
            $in['precision']),
        default => throw new RuntimeException('Unknown functions.php golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/functions.php::' . $function, 'cases' => $output]);
