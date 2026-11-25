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

function wprs_bp_add_filters(array $filters): void {
    foreach ($filters as $f) {
        $priority = $f['priority'] ?? 10;
        switch ($f['kind']) {
            case 'types':
                add_filter('hooked_block_types', static function ($types, $position, $anchor) use ($f) {
                    if ($anchor === $f['anchor'] && $position === $f['position']) { return array_merge($types, $f['add']); }
                    return $types;
                }, $priority, 3);
                break;
            case 'types_clear':
                add_filter('hooked_block_types', static function ($types, $position, $anchor) use ($f) {
                    return $anchor === $f['anchor'] ? array() : $types;
                }, $priority, 3);
                break;
            case 'block_attrs':
                add_filter('hooked_block', static function ($block, $type) use ($f) {
                    if ($type === $f['type']) { $block['attrs'] = $f['attrs']; }
                    return $block;
                }, 10, 2);
                break;
            case 'block_null':
                add_filter('hooked_block', static function ($block, $type) use ($f) {
                    return $type === $f['type'] ? null : $block;
                }, 10, 2);
                break;
            case 'specific':
                add_filter('hooked_block_' . $f['type'], static function ($block) use ($f) {
                    $block['innerHTML'] = $f['html'];
                    $block['innerContent'] = '' === $f['html'] ? array() : array($f['html']);
                    return $block;
                }, 10, 1);
                break;
        }
    }
}
function wprs_bp_remove_filters(): void {
    remove_all_filters('hooked_block_types');
    remove_all_filters('hooked_block');
    foreach (['x/a', 'x/b', 'core/paragraph', 'core/more', 'core/navigation', 'x/c'] as $type) {
        remove_all_filters('hooked_block_' . $type);
    }
}

$diagnostics = [];
add_action('doing_it_wrong_run', static function ($f, $m, $v) use (&$diagnostics) { $diagnostics[] = [$f, $m]; }, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $diagnostics = [];
    $text = isset($in['hex']) ? hex2bin($in['hex']) : null;
    if (isset($in['filters'])) { wprs_bp_add_filters($in['filters']); }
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
        'apply_block_hooks_to_content' => bin2hex(apply_block_hooks_to_content($text, null, $in['callback'])),
        '_wp_filter_post_meta_footnotes' => bin2hex(_wp_filter_post_meta_footnotes($text)),
        '_wp_footnotes_kses_init' => (static function () use ($in) {
            _wp_footnotes_remove_filters();
            $results = [];
            foreach ($in['ops'] as $op) {
                switch ($op['op']) {
                    case 'init': wp_set_current_user($op['can'] ? 1 : 0); _wp_footnotes_kses_init(); $r = null; break;
                    case 'remove': _wp_footnotes_remove_filters(); $r = null; break;
                    case 'force': $r = wprs_url_transport(_wp_footnotes_force_filtered_html_on_import_filter($op['arg'])); break;
                    case 'has': $r = has_filter('sanitize_post_meta_footnotes', '_wp_filter_post_meta_footnotes'); break;
                    default: $r = bin2hex(apply_filters('sanitize_post_meta_footnotes', hex2bin($op['hex'])));
                }
                $results[] = $r;
            }
            _wp_footnotes_remove_filters();
            wp_set_current_user(0);
            return $results;
        })(),
        'get_dynamic_block_names' => get_dynamic_block_names(),
        'get_hooked_blocks' => wprs_url_transport(get_hooked_blocks()),
        'insert_hooked_blocks', 'set_ignored_hooked_blocks_metadata' => (static function () use ($function, $in, $text) {
            $blocks = parse_blocks($text);
            $anchor = $blocks[0] ?? null;
            if (null === $anchor) { return null; }
            $markup = $function($anchor, $in['position'], $in['hooked'], null);
            return ['markup' => bin2hex($markup), 'anchor' => wprs_url_transport($anchor)];
        })(),
        'traverse_and_serialize_blocks' => bin2hex(traverse_and_serialize_blocks(parse_blocks($text), wprs_bp_callback($in['pre'], 'pre'), wprs_bp_callback($in['post'], 'post'))),
    };
    if (isset($in['filters'])) { wprs_bp_remove_filters(); }
    if ('wp_migrate_old_typography_shape' === $function) { $value['notices'] = $diagnostics; }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/blocks.php::' . $function, 'cases' => $output]);
