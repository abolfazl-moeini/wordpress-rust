<?php
// Loaded only by WP-CLI against the disposable native reference site (en_US,
// no plugins, the smoke fixture). Dumps the registry-derived data the block
// editor screen inlines, for the active bundled theme:
//   - get_block_editor_server_block_settings() (block definitions, with the
//     variation callbacks evaluated for this registration state);
//   - the registered block bindings sources as edit-form-blocks.php lists
//     them;
//   - get_block_bindings_supported_attributes() per block type.
// The output is committed as wp-includes/wprs-blocks/data/block-editor-data.json;
// the editor screen cases re-verify it against the oracle on every run.
//
// Regenerate:
//   wp eval-file harness/php/block-editor-data.php > wp-includes/wprs-blocks/data/block-editor-data.json
require_once ABSPATH . 'wp-admin/includes/post.php';
$sources = [];
foreach (get_all_registered_block_bindings_sources() as $source) {
    $sources[] = ['name' => $source->name, 'label' => $source->label, 'usesContext' => $source->uses_context];
}
$supported = [];
foreach (array_keys(WP_Block_Type_Registry::get_instance()->get_all_registered()) as $block_type) {
    $attributes = get_block_bindings_supported_attributes($block_type);
    if (!empty($attributes)) {
        $supported[$block_type] = $attributes;
    }
}
// The stored template parts the template-part variations were built from.
global $wpdb;
$parts = $wpdb->get_results("SELECT ID, post_name, post_status, post_modified_gmt FROM $wpdb->posts WHERE post_type = 'wp_template_part' ORDER BY ID", ARRAY_A);
$out = [
    'reference_version' => get_bloginfo('version'),
    'stylesheet' => get_stylesheet(),
    'stored_template_parts' => $parts,
    'definitions' => get_block_editor_server_block_settings(),
    'bindings_sources' => $sources,
    'bindings_supported_attributes' => $supported,
];
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
