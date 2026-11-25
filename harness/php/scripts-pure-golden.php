<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Runs the real pinned pure helpers of wp-includes/script-loader.php.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    foreach (['should_load_separate_core_block_assets' => 'sep', 'should_load_block_assets_on_demand' => 'demand'] as $hook => $key) {
        remove_all_filters($hook);
        if (isset($in[$key]) || (array_key_exists($key, $in) && 'unset' !== $in[$key])) {
            $value = $in[$key];
            if ('unset' !== $value) { add_filter($hook, static fn() => $value); }
        }
    }
    $value = match ($function) {
        'wp_js_dataset_name' => (static function () use ($in) { $r = wp_js_dataset_name(hex2bin($in['hex'])); return null === $r ? null : bin2hex($r); })(),
        'wp_html_custom_data_attribute_name' => (static function () use ($in) { $r = wp_html_custom_data_attribute_name(hex2bin($in['hex'])); return null === $r ? null : bin2hex($r); })(),
        'wp_prototype_before_jquery' => wp_prototype_before_jquery($in['handles']),
        '_wp_normalize_relative_css_links' => bin2hex(_wp_normalize_relative_css_links(hex2bin($in['css']), hex2bin($in['url']))),
        'wp_scripts_get_suffix' => wp_scripts_get_suffix($in['type']),
        'wp_should_load_separate_core_block_assets' => wprs_url_transport(wp_should_load_separate_core_block_assets()),
        'wp_should_load_block_assets_on_demand' => wprs_url_transport(wp_should_load_block_assets_on_demand()),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
foreach (['should_load_separate_core_block_assets', 'should_load_block_assets_on_demand'] as $hook) { remove_all_filters($hook); }
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/script-loader.php::' . $function, 'cases' => $output]);
