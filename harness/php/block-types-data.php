<?php
// Export the stable fields of the REST block type registry from the pinned,
// plugin-free en_US reference. Run through WP-CLI with this file both as
// --require and as the eval-file argument. Set WPRS_BLOCK_TYPES_THEME to
// override the theme during bootstrap without changing the database.
// Save the four dumps (Twenty Twenty-Five, Twenty Twenty-Four,
// Twenty Twenty-Three, and Twenty Twenty-One), then assemble them with:
//   php harness/php/block-types-data.php --assemble tt5.json tt4.json tt3.json tt1.json
// Redirect the assembled output to wp-includes/wprs-rest/data/block-types.json.
if (($argv[1] ?? '') === '--assemble') {
    $read = static fn($path) => json_decode(file_get_contents($path), true, flags: JSON_THROW_ON_ERROR);
    $encode = static fn($value) => json_encode($value, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    $blocks = $read($argv[2]);
    echo "{\n  \"blocks\": [\n    ", implode(",\n    ", array_map($encode, $blocks)), "\n  ],\n  \"themes\": {";
    $overrides = [];
    $themes = ['twentytwentyfour' => $argv[3], 'twentytwentythree' => $argv[4], 'twentytwentyone' => $argv[5]];
    foreach ($themes as $theme => $path) {
        $patch = [];
        $other = $read($path);
        if (array_keys($blocks) !== array_keys($other)) {
            throw new RuntimeException("Block registration differs for $theme");
        }
        foreach ($other as $name => $fields) {
            foreach ($fields as $field => $value) {
                if ($blocks[$name][$field] !== $value) {
                    $patch[$name][$field] = $value;
                }
            }
        }
        $overrides[] = $encode($theme) . ': ' . $encode($patch);
    }
    echo "\n    ", implode(",\n    ", $overrides), "\n  }\n}\n";
    return;
}

if (!function_exists('did_action')) {
    $theme = getenv('WPRS_BLOCK_TYPES_THEME');
    if ($theme) {
        foreach (['template', 'stylesheet'] as $option) {
            WP_CLI::add_wp_hook("pre_option_$option", static fn() => $theme);
        }
    }
    return;
}

$controller = new WP_REST_Block_Types_Controller();
$request = new WP_REST_Request('GET');
$rows = [];
foreach (WP_Block_Type_Registry::get_instance()->get_all_registered() as $name => $block) {
    $data = $controller->prepare_item_for_response($block, $request)->get_data();
    if ($name === 'core/template-part') {
        // Its variations are built from the current site's template parts.
        unset($data['variations']);
    }
    $rows[$name] = $data;
}
echo json_encode($rows, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION), "\n";
