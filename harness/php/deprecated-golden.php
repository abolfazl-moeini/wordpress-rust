<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Calls the real pinned wp-includes/deprecated.php functions and
// records the deprecated_function_run action alongside each result.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
add_filter('deprecated_function_trigger_error', '__return_false');
add_filter('deprecated_argument_trigger_error', '__return_false');
set_error_handler(static fn() => true, E_WARNING | E_DEPRECATED | E_NOTICE);

function wprs_value_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$key, $item]) { $array[wprs_value_in($key)] = wprs_value_in($item); }
    return $array;
}
function wprs_observe(callable $fn): array {
    $calls = [];
    $obs = static function (...$args) use (&$calls) { $calls[] = array_map('wprs_url_transport', $args); };
    add_action('deprecated_function_run', $obs, 10, 3);
    try { $res = $fn(); } finally { remove_action('deprecated_function_run', $obs, 10); }
    return ['result' => wprs_url_transport($res), 'calls' => $calls];
}

function wprs_with_options(array $in, callable $fn) {
    $fs = [];
    foreach (['home', 'blog_public'] as $name) {
        if (isset($in[$name])) {
            $f = static fn() => $in[$name];
            add_filter("pre_option_$name", $f);
            $fs[$name] = $f;
        }
    }
    try { return $fn(); } finally { foreach ($fs as $name => $f) { remove_filter("pre_option_$name", $f); } }
}
function wprs_echoed(callable $fn) { ob_start(); try { $fn(); } finally { $out = ob_get_clean(); } return $out; }

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $text = isset($in['hex']) ? hex2bin($in['hex']) : null;
    $value = match ($function) {
        'addslashes_gpc', 'format_to_post', 'addslashes_strings_only', 'wp_slash_strings_only' => wprs_observe(
            static fn() => $function(wprs_value_in($in['value']))),
        'attribute_escape', 'js_escape', 'like_escape', 'wp_kses_js_entities' => wprs_observe(
            static fn() => $function($text)),
        'clean_url' => wprs_observe(static fn() => clean_url($text, $in['protocols'], $in['context'])),
        'wp_specialchars' => wprs_observe(static fn() => null === $in['args']
            ? wp_specialchars($text)
            : wp_specialchars($text, $in['args']['quote'], $in['args']['charset'], $in['args']['double'])),
        'clean_pre' => wprs_observe(static fn() => isset($in['text'])
            ? clean_pre(hex2bin($in['text']))
            : clean_pre([0 => '', 1 => hex2bin($in['m1']), 2 => hex2bin($in['m2'])])),
        'funky_javascript_fix' => wprs_observe(static function () use ($in, $text) {
            $GLOBALS['is_winIE'] = $in['ie'];
            $GLOBALS['is_macIE'] = false;
            try { return funky_javascript_fix($text); } finally { $GLOBALS['is_winIE'] = false; }
        }),
        'wp_timezone_supported', 'gzip_compression', 'global_terms_enabled', 'is_comments_popup' => wprs_observe(
            static fn() => $function()),
        'is_plugin_page' => wprs_observe(static function () use ($in) {
            if ($in['set']) { $GLOBALS['plugin_page'] = 'x'; } else { unset($GLOBALS['plugin_page']); }
            try { return is_plugin_page(); } finally { unset($GLOBALS['plugin_page']); }
        }),
        'debug_fopen' => wprs_observe(static fn() => debug_fopen($text, 'r')),
        'debug_fclose' => wprs_observe(static fn() => debug_fclose($text)),
        'debug_fwrite' => wprs_observe(static fn() => debug_fwrite($text, $text)),
        'default_topic_count_text' => ['result' => wprs_url_transport(default_topic_count_text(wprs_value_in($in['value']))), 'calls' => []],
        'wp_convert_bytes_to_hr' => wprs_observe(static fn() => wp_convert_bytes_to_hr(wprs_value_in($in['n']))),
        'wp_htmledit_pre', 'wp_richedit_pre' => wprs_observe(static fn() => $function($text)),
        'get_settings' => wprs_observe(static fn() => wprs_with_options($in, static fn() => get_settings($in['name']))),
        'make_url_footnote' => wprs_observe(static fn() => wprs_with_options($in, static fn() => make_url_footnote($text))),
        'noindex', 'wp_no_robots' => wprs_observe(static fn() => wprs_with_options($in, static fn() => wprs_echoed($function))),
        'popuplinks' => wprs_observe(static fn() => popuplinks($text)),
        'wp_skip_border_serialization', 'wp_skip_spacing_serialization', 'wp_skip_dimensions_serialization' => wprs_observe(
            static fn() => $function((object) ['supports' => wprs_value_in($in['supports'])])),
        'wp_tinycolor_bound01' => wprs_observe(static fn() => wp_tinycolor_bound01(wprs_value_in($in['n']), $in['max'])),
        '_wp_tinycolor_bound_alpha' => wprs_observe(static fn() => _wp_tinycolor_bound_alpha(wprs_value_in($in['n']))),
        'wp_tinycolor_rgb_to_rgb' => wprs_observe(static fn() => wp_tinycolor_rgb_to_rgb(
            ['r' => wprs_value_in($in['r']), 'g' => wprs_value_in($in['g']), 'b' => wprs_value_in($in['b'])])),
        'wp_tinycolor_hsl_to_rgb' => wprs_observe(static fn() => wp_tinycolor_hsl_to_rgb(
            ['h' => wprs_value_in($in['h']), 's' => wprs_value_in($in['s']), 'l' => wprs_value_in($in['l'])])),
        'wp_tinycolor_hue_to_rgb' => wprs_observe(static fn() => wp_tinycolor_hue_to_rgb($in['p'], $in['q'], $in['t'])),
        'wp_tinycolor_string_to_rgb' => wprs_observe(static fn() => wp_tinycolor_string_to_rgb($text)),
        'funky_javascript_callback' => ['result' => wprs_url_transport(funky_javascript_callback([0 => '', 1 => $text])), 'calls' => []],
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/deprecated.php::' . $function, 'cases' => $output]);
