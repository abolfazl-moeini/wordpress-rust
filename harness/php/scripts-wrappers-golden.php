<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs the pinned WP_Scripts deprecated wrappers print_inline_script() and
// print_scripts_l10n(), and the dependency warning message of WP_Dependencies/WP_Scripts/WP_Styles.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

$GLOBALS['wprs_sw_deprecations'] = [];
add_action('deprecated_function_run', static function ($fn, $replacement, $version) {
    $GLOBALS['wprs_sw_deprecations'][] = [['hex' => bin2hex($fn)], ['hex' => bin2hex((string) $replacement)], ['hex' => bin2hex($version)]];
}, 10, 3);
add_filter('deprecated_function_trigger_error', '__return_false');

function sw_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[sw_in($k)] = sw_in($val);
    }
    return $array;
}

function sw_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, sw_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function sw_setup($in) {
    $s = wp_scripts();
    foreach ($in['handles'] as $handle) {
        $s->add($handle, 'https://example.test/' . $handle . '.js', [], '1.0');
    }
    foreach ($in['inline'] as $item) {
        $s->add_inline_script($item['handle'], sw_in($item['data']), $item['position']);
    }
    foreach ($in['localize'] as $item) {
        $s->localize($item['handle'], $item['object'], sw_in($item['l10n']));
    }
    return $s;
}

function sw_teardown($in) {
    $s = wp_scripts();
    foreach ($in['handles'] as $handle) { $s->remove($handle); }
}

function sw_run_inline($in) {
    $s = sw_setup($in);
    $GLOBALS['wprs_sw_deprecations'] = [];
    $ret = $s->print_inline_script($in['call']['handle'], $in['call']['position'], false);
    $result = ['ret' => sw_out($ret), 'notices' => $GLOBALS['wprs_sw_deprecations']];
    sw_teardown($in);
    return $result;
}

function sw_run_l10n($in) {
    $s = sw_setup($in);
    $GLOBALS['wprs_sw_deprecations'] = [];
    $ret = $s->print_scripts_l10n($in['call']['handle'], false);
    $result = ['ret' => sw_out($ret), 'notices' => $GLOBALS['wprs_sw_deprecations']];
    sw_teardown($in);
    return $result;
}

function sw_run_warning($in) {
    $handle = sw_in($in['handle']);
    $missing = sw_in($in['missing']);
    $out = [];
    foreach ([WP_Dependencies::class, WP_Scripts::class, WP_Styles::class] as $class) {
        $m = new ReflectionMethod($class, 'get_dependency_warning_message');
        $object = (new ReflectionClass($class))->newInstanceWithoutConstructor();
        $out[] = sw_out($m->invoke($object, $handle, $missing));
    }
    return $out;
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'WP_Scripts::print_inline_script' => sw_run_inline($in),
        'WP_Scripts::print_scripts_l10n' => sw_run_l10n($in),
        'WP_Dependencies::get_dependency_warning_message' => sw_run_warning($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/' . ($function === 'WP_Dependencies::get_dependency_warning_message' ? 'class-wp-dependencies.php' : 'class-wp-scripts.php') . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
