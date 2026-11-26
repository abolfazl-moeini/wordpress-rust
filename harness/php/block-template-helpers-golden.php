<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pure helpers of the pinned wp-includes/block-template-utils.php.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$GLOBALS['wprs_bt_traces'] = [];
add_action('wp_trigger_error_always_run', static function ($fn, $msg, $level) {
    $GLOBALS['wprs_bt_traces'][] = [['hex' => bin2hex($fn)], ['hex' => bin2hex($msg)], $level];
}, 10, 3);

function bt_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[bt_in($k)] = bt_in($val); }
    return $a;
}

function bt_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, bt_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}

function bt_run($function, $in) {
    $GLOBALS['wprs_bt_traces'] = [];
    $hooks = [];
    if (!empty($in['hook'])) {
        $names = ['index', 'page', 'frontpage', '404', 'archive', 'attachment', 'author', 'category', 'date', 'embed', 'home', 'paged', 'privacypolicy', 'search', 'single', 'singular', 'tag', 'taxonomy'];
        foreach ($names as $n) { $cb = static fn($h) => array_merge($h, ["hooked-$n"]); add_filter("{$n}_template_hierarchy", $cb); $hooks[] = ["{$n}_template_hierarchy", $cb]; }
        $cb2 = static fn($a) => array_merge($a, [['area' => 'sidebar', 'label' => 'Sidebar']]);
        add_filter('default_wp_template_part_areas', $cb2); $hooks[] = ['default_wp_template_part_areas', $cb2];
    }
    switch ($function) {
        case 'get_template_hierarchy': $r = bt_out(get_template_hierarchy(bt_in($in['slug']), $in['custom'], bt_in($in['prefix']))); break;
        case 'wp_is_theme_directory_ignored': $r = wp_is_theme_directory_ignored(bt_in($in['path'])); break;
        case '_flatten_blocks':
            $blocks = bt_in($in['blocks']);
            $flat = _flatten_blocks($blocks);
            $r = bt_out(array_map(static fn($b) => $b, $flat)); break;
        case '_inject_theme_attribute_in_template_part_block':
            add_filter('stylesheet', static fn() => 'my-theme');
            $b = bt_in($in['block']); _inject_theme_attribute_in_template_part_block($b); $r = bt_out($b);
            remove_all_filters('stylesheet'); break;
        case '_remove_theme_attribute_from_template_part_block':
            $b = bt_in($in['block']); _remove_theme_attribute_from_template_part_block($b); $r = bt_out($b); break;
        case '_filter_block_template_part_area': $r = bt_out(_filter_block_template_part_area(bt_in($in['area']))); break;
    }
    foreach ($hooks as [$t, $cb]) { remove_filter($t, $cb); }
    return ['result' => $r, 'traces' => $GLOBALS['wprs_bt_traces']];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => bt_run($function, $case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/block-template-utils.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
