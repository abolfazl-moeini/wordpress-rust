<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Runs the real pinned pure helpers of wp-includes/theme.php.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        '_wp_customize_changeset_filter_insert_post_data' => wprs_url_transport(_wp_customize_changeset_filter_insert_post_data($in['post'], $in['supplied'])),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/theme.php::' . $function, 'cases' => $output]);
