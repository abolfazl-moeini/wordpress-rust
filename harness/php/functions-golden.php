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
// A PHP value from the corpus transport: {"hex"} strings and {"array": [[key, value], ...]}.
function wprs_value_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$key, $item]) { $array[wprs_value_in($key)] = wprs_value_in($item); }
    return $array;
}
if ($function === 'wp_list_pluck' || $function === 'wp_filter_object_list' || $function === 'size_format') {
    // A row without the field reads null with an "Undefined array key" warning, and size_format()
    // divides a leading-numeric string with an "A non-numeric value" warning; keep them out of the output.
    set_error_handler(static fn() => true, E_WARNING);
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
        'wp_parse_list', 'wp_parse_id_list', 'wp_is_numeric_array' =>
            wprs_url_transport($function(wprs_value_in($in['value']))),
        'wp_array_slice_assoc' => wprs_url_transport(wp_array_slice_assoc(wprs_value_in($in['array']),
            wprs_value_in($in['keys']))),
        '_wp_array_get' => wprs_url_transport(_wp_array_get(wprs_value_in($in['array']), wprs_value_in($in['path']),
            wprs_value_in($in['value']))),
        '_wp_array_set' => (static function () use ($in) {
            $array = wprs_value_in($in['array']);
            _wp_array_set($array, wprs_value_in($in['path']), wprs_value_in($in['value']));
            return wprs_url_transport($array);
        })(),
        'wp_checkdate' => wp_checkdate(wprs_value_in($in['month']), wprs_value_in($in['day']),
            wprs_value_in($in['year']), wprs_value_in($in['source'])),
        'wp_list_pluck' => wprs_url_transport(wp_list_pluck(wprs_value_in($in['list']), wprs_value_in($in['field']),
            wprs_value_in($in['index_key']))),
        'maybe_serialize', 'maybe_unserialize' => wprs_url_transport($function(wprs_value_in($in['value']))),
        'wp_filter_object_list' => wprs_url_transport(wp_filter_object_list(wprs_value_in($in['list']),
            wprs_value_in($in['args']), wprs_value_in($in['operator']), wprs_value_in($in['field']))),
        'wp_list_filter' => wprs_url_transport(wp_list_filter(wprs_value_in($in['list']), wprs_value_in($in['args']),
            wprs_value_in($in['operator']))),
        '_wp_to_kebab_case' => wprs_url_transport(_wp_to_kebab_case($text)),
        'number_format_i18n', 'size_format' => wprs_url_transport($function(wprs_value_in($in['value']),
            wprs_value_in($in['decimals']))),
        default => throw new RuntimeException('Unknown functions.php golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/functions.php::' . $function, 'cases' => $output]);
