<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Calls the self-contained functions of the pinned deprecated.php and records the
// return value and the deprecated_function_run notices.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function dp_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[dp_in($k)] = dp_in($val); }
    return $a;
}
function dp_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, dp_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}

$GLOBALS['wprs_dp_notices'] = [];
add_action('deprecated_function_run', static function ($fn, $replacement, $version) {
    $GLOBALS['wprs_dp_notices'][] = [dp_out($fn), dp_out($replacement), dp_out($version)];
}, 10, 3);
add_filter('deprecated_function_trigger_error', '__return_false');

function dp_run($in) {
    $GLOBALS['wprs_dp_notices'] = [];
    $cbs = [];
    if (!empty($in['filter'])) {
        foreach (['gettext', 'ngettext'] as $h) {
            $cb = static fn($t) => $t . '|' . $h;
            add_filter($h, $cb, 10, 1);
            $cbs[] = [$h, $cb];
        }
    }
    $args = dp_in($in['args']);
    $name = $in['fn'];
    switch ($name) {
        case '_usort_terms_by_name': $r = _usort_terms_by_name((object) ['name' => $args[0]], (object) ['name' => $args[1]]); break;
        case '_get_post_ancestors': $post = 1; $r = _get_post_ancestors($post); break;
        case 'preview_theme_ob_filter_callback': $r = preview_theme_ob_filter_callback([]); break;
        default: $r = $name(...$args);
    }
    foreach ($cbs as [$h, $cb]) { remove_filter($h, $cb, 10); }
    return ['ret' => dp_out($r), 'notices' => $GLOBALS['wprs_dp_notices']];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => dp_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/deprecated.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
