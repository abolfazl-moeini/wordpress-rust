<?php
// theme.json resolution oracle: raw data per origin, the merged tree and the
// block metadata (selectors) WP_Theme_JSON derives from registered blocks.
$out = [
    'core' => WP_Theme_JSON_Resolver::get_core_data()->get_raw_data(),
    'blocks' => WP_Theme_JSON_Resolver::get_block_data()->get_raw_data(),
    'theme' => WP_Theme_JSON_Resolver::get_theme_data()->get_raw_data(),
    'user' => WP_Theme_JSON_Resolver::get_user_data()->get_raw_data(),
    'merged' => WP_Theme_JSON_Resolver::get_merged_data()->get_raw_data(),
];
$metadata = new ReflectionMethod(WP_Theme_JSON::class, 'get_blocks_metadata');
$out['blocks_metadata'] = $metadata->invoke(null);
if (empty($args[0])) { echo wp_json_encode($out, JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION); }

// Optional user documents exercise merging without writing fixture posts.
if (!empty($args[0])) {
    $documents = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
    $results = [];
    foreach ($documents as $document) {
        $user = new WP_Theme_JSON($document ?? ['version' => 3], 'custom');
        $merged = new WP_Theme_JSON();
        $merged->merge(WP_Theme_JSON_Resolver::get_core_data());
        $merged->merge(WP_Theme_JSON_Resolver::get_block_data());
        $merged->merge(WP_Theme_JSON_Resolver::get_theme_data());
        $merged->merge($user);
        $row = array_intersect_key($out, array_flip(['core', 'blocks', 'theme']));
        $row['user'] = $user->get_raw_data();
        $row['merged'] = $merged->get_raw_data();
        $row['variables'] = $merged->get_stylesheet(['variables']);
        $row['presets'] = $merged->get_stylesheet(['presets']);
        $row['styles'] = $merged->get_stylesheet(['styles']);
        add_filter('wp_theme_json_get_style_nodes', 'wp_filter_out_block_nodes');
        $origins = ['default', 'theme', 'custom'];
        $base = $merged->get_stylesheet(['variables'], $origins) . $merged->get_stylesheet(['styles', 'presets'], $origins);
        remove_filter('wp_theme_json_get_style_nodes', 'wp_filter_out_block_nodes');
        $blocks = [];
        foreach ($merged->get_styles_block_nodes() as $metadata) {
            $blocks[] = [wp_get_block_name_from_theme_json_path($metadata['path']), $merged->get_styles_for_block($metadata)];
        }
        $row['front'] = ['base' => $base . $merged->get_stylesheet(['custom-css']), 'blocks' => $blocks];
        $row['body'] = $merged->get_styles_for_block(['path' => ['styles'], 'selector' => 'body']);
        $row['root_layout'] = $merged->get_root_layout_rules('body', ['path' => ['styles'], 'selector' => 'body']);
        $results[] = $row;
    }
    echo wp_json_encode($results, JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
}
