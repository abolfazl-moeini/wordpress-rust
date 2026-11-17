<?php
/**
 * Harness-only generator: captures the register_block_style() calls a bundled
 * theme's functions.php makes on 'init' (block name, style name, inline_style,
 * style_handle) by running only those callbacks against stubs. Output is JSON
 * the product embeds; the product never reads PHP.
 *
 * Usage: php generate-theme-block-styles.php <theme-dir> > <out.json>
 */
$dir = $argv[1];
$GLOBALS['captured'] = [];
$GLOBALS['actions'] = [];
define('ABSPATH', '/');
function __($t, $d = null) { return $t; }
function _x($t, $c, $d = null) { return $t; }
function add_action($hook, $cb, $p = 10, $a = 1) { $GLOBALS['actions'][$hook][] = $cb; }
function add_filter($hook, $cb, $p = 10, $a = 1) {}
function register_block_style($block, $props) {
    $GLOBALS['captured'][] = ['block' => $block] + array_intersect_key($props, array_flip(['name', 'inline_style', 'style_handle']));
}
foreach (['register_block_pattern_category', 'register_block_bindings_source', 'add_theme_support', 'add_editor_style', 'wp_enqueue_style', 'wp_enqueue_block_style', 'get_parent_theme_file_uri', 'get_parent_theme_file_path', 'get_template_directory_uri', 'wp_get_theme', 'get_template', 'wp_style_is', 'wp_register_style'] as $fn) {
    if (!function_exists($fn)) { eval("function $fn(...\$a) { return null; }"); }
}
require "$dir/functions.php";
foreach ($GLOBALS['actions']['init'] ?? [] as $cb) {
    if (is_string($cb) && str_ends_with($cb, '_block_styles')) { $cb(); }
}
echo json_encode($GLOBALS['captured'], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
