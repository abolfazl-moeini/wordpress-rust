<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Runs the real pinned pure helpers of wp-includes/blocks.php.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function wprs_bp_name($block) {
    if (null === $block) { return '-'; }
    return null === $block['blockName'] ? 'null' : $block['blockName'];
}
function wprs_bp_callback(string $kind, string $label) {
    if ('none' === $kind) { return null; }
    if ('tag' === $kind) {
        return static function (&$block, &$parent, $sibling) use ($label) {
            return '[' . $label . ' ' . wprs_bp_name($block) . ' in ' . wprs_bp_name($parent) . ' sibling ' . wprs_bp_name($sibling) . ']';
        };
    }
    return static function (&$block, &$parent, $sibling) {
        $block['attrs']['seen'] = null === $parent ? 0 : 1;
        if (null !== $parent) { $parent['attrs']['kids'] = ($parent['attrs']['kids'] ?? 0) + 1; }
        return '';
    };
}

$diagnostics = [];
add_action('doing_it_wrong_run', static function ($f, $m, $v) use (&$diagnostics) { $diagnostics[] = [$f, $m]; }, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $diagnostics = [];
    $text = isset($in['hex']) ? hex2bin($in['hex']) : null;
    $value = match ($function) {
        'remove_block_asset_path_prefix' => bin2hex(remove_block_asset_path_prefix($text)),
        'generate_block_asset_handle' => $in['index'] > 0 || true
            ? generate_block_asset_handle($in['name'], $in['field'], $in['index']) : null,
        'get_comment_delimited_block_content' => bin2hex(get_comment_delimited_block_content($in['name'], $in['attrs'], hex2bin($in['content']))),
        'has_block' => has_block($in['name'], hex2bin($in['content'])),
        'remove_serialized_parent_block' => bin2hex(remove_serialized_parent_block($text)),
        'extract_serialized_parent_block' => bin2hex(extract_serialized_parent_block($text)),
        'wp_migrate_old_typography_shape' => ['result' => wprs_url_transport(wp_migrate_old_typography_shape($in['metadata'])), 'notices' => $diagnostics],
        'get_block_metadata_i18n_schema' => json_encode(get_block_metadata_i18n_schema(), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE),
        'traverse_and_serialize_block' => (static function () use ($in, $text) {
            $blocks = parse_blocks($text);
            if (!$blocks) { return null; }
            $block = $blocks[$in['index'] % count($blocks)];
            return bin2hex(traverse_and_serialize_block($block, wprs_bp_callback($in['pre'], 'pre'), wprs_bp_callback($in['post'], 'post')));
        })(),
        'traverse_and_serialize_blocks' => bin2hex(traverse_and_serialize_blocks(parse_blocks($text), wprs_bp_callback($in['pre'], 'pre'), wprs_bp_callback($in['post'], 'post'))),
    };
    if ('wp_migrate_old_typography_shape' === $function) { $value['notices'] = $diagnostics; }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/blocks.php::' . $function, 'cases' => $output]);
