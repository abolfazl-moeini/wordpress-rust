<?php
require_once __DIR__ . "/golden-output.php";
// The test callback mirrored by src/shortcodes_vectors.rs.
function wprs_shortcode_echo($atts, $content, $tag) {
    if (is_array($atts) && isset($atts['r'])) {
        return $atts['r'];
    }
    return '{' . $tag . '|' . ($content ?? '~') . '}';
}
function wprs_scalar($v) { return is_array($v) ? hex2bin($v['hex']) : $v; }
function wprs_pairs($list) {
    $out = [];
    foreach ($list as [$k, $v]) { $out[hex2bin($k)] = wprs_scalar($v); }
    return $out;
}
// Observers mirrored by src/shortcodes_vectors.rs: record each call's arguments.
$GLOBALS['wprs_calls'] = [];
function wprs_observe(...$args) {
    $GLOBALS['wprs_calls'][] = array_map('wprs_url_transport', $args);
    return $args[0] ?? null;
}
// add/remove/remove_all/shortcode_exists over one op sequence, from an empty registry.
function wprs_registry_ops($ops) {
    $GLOBALS['wprs_calls'] = [];
    remove_all_shortcodes();
    add_filter('doing_it_wrong_trigger_error', '__return_false');
    add_action('doing_it_wrong_run', 'wprs_observe', 10, 3);
    $log = [];
    foreach ($ops as $op) {
        $tag = isset($op['tag']) ? hex2bin($op['tag']) : null;
        $log[] = match ($op['op']) {
            'add' => add_shortcode($tag, '__return_empty_string'),
            'remove' => remove_shortcode($tag),
            'remove_all' => remove_all_shortcodes(),
            'exists' => shortcode_exists($tag),
        };
    }
    remove_action('doing_it_wrong_run', 'wprs_observe', 10);
    remove_filter('doing_it_wrong_trigger_error', '__return_false');
    return ['log' => $log, 'tags' => array_keys($GLOBALS['shortcode_tags']), 'calls' => $GLOBALS['wprs_calls']];
}
function wprs_shortcode_atts_case($in) {
    $GLOBALS['wprs_calls'] = [];
    $shortcode = hex2bin($in['shortcode']);
    add_filter("shortcode_atts_{$shortcode}", 'wprs_observe', 10, 4);
    $atts = is_array($in['atts']) && !isset($in['atts']['hex']) ? wprs_pairs($in['atts']) : wprs_scalar($in['atts']);
    $out = shortcode_atts(wprs_pairs($in['pairs']), $atts, $shortcode);
    remove_filter("shortcode_atts_{$shortcode}", 'wprs_observe', 10);
    return ['result' => $out, 'calls' => $GLOBALS['wprs_calls']];
}
function wprs_do_shortcode_tag_case($in) {
    $GLOBALS['wprs_calls'] = [];
    remove_all_shortcodes();
    $tag = hex2bin($in['tag']);
    if ($in['mode'] === 'echo') {
        add_shortcode($tag, 'wprs_shortcode_echo');
    } elseif ($in['mode'] === 'empty') {
        add_shortcode($tag, '__return_empty_string');
    } elseif ($in['mode'] === 'invalid') {
        $GLOBALS['shortcode_tags'][$tag] = 'wprs_nonexistent_callback_fn';
    }
    $pre_cb = static function ($ret, $t, $attr, $m) use ($in) {
        $GLOBALS['wprs_calls'][] = ['pre_do_shortcode_tag', array_map('wprs_url_transport', [$ret, $t, $attr, $m])];
        return null === $in['pre'] ? $ret : hex2bin($in['pre']);
    };
    $post_cb = static function ($out, $t, $attr, $m) use ($in) {
        $GLOBALS['wprs_calls'][] = ['do_shortcode_tag', array_map('wprs_url_transport', [$out, $t, $attr, $m])];
        return null === $in['post'] ? $out : hex2bin($in['post']);
    };
    $wrong_cb = static function (...$args) {
        $GLOBALS['wprs_calls'][] = ['doing_it_wrong_run', array_map('wprs_url_transport', $args)];
    };
    add_filter('doing_it_wrong_trigger_error', '__return_false');
    add_action('doing_it_wrong_run', $wrong_cb, 10, 3);
    add_filter('pre_do_shortcode_tag', $pre_cb, 10, 4);
    add_filter('do_shortcode_tag', $post_cb, 10, 4);
    $m = array_map('hex2bin', $in['m']);
    set_error_handler(static fn() => true, E_WARNING);
    try {
        $result = do_shortcode_tag($m);
    } finally {
        restore_error_handler();
        remove_filter('pre_do_shortcode_tag', $pre_cb, 10);
        remove_filter('do_shortcode_tag', $post_cb, 10);
        remove_action('doing_it_wrong_run', $wrong_cb, 10);
        remove_filter('doing_it_wrong_trigger_error', '__return_false');
    }
    return ['result' => $result, 'calls' => $GLOBALS['wprs_calls']];
}
// Test oracle only. Calls the real pinned shortcodes.php helpers; the
// registered tag list is set per case and restored afterwards.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
global $shortcode_tags;
$saved = $shortcode_tags;
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $text = isset($in['hex']) ? hex2bin($in['hex']) : null;
    if (isset($in['registered'])) {
        remove_all_shortcodes();
        $callback = ($in['callback'] ?? '') === 'echo' ? 'wprs_shortcode_echo' : '__return_empty_string';
        foreach ($in['registered'] as $tag) { add_shortcode(hex2bin($tag), $callback); }
    }
    $value = match ($function) {
        'get_shortcode_regex' => get_shortcode_regex(array_map('hex2bin', $in['tagnames'])),
        'get_shortcode_atts_regex' => get_shortcode_atts_regex(),
        'shortcode_parse_atts', 'unescape_invalid_shortcodes', 'get_shortcode_tags_in_content',
        'strip_shortcodes' => $function($text),
        'has_shortcode' => has_shortcode($text, hex2bin($in['tag'])),
        'do_shortcode' => do_shortcode($text, $in['ignore_html']),
        'apply_shortcodes' => apply_shortcodes($text, $in['ignore_html']),
        '_filter_do_shortcode_context' => _filter_do_shortcode_context(),
        'do_shortcode_tag' => wprs_do_shortcode_tag_case($in),
        'do_shortcodes_in_html_tags' => do_shortcodes_in_html_tags($text, $in['ignore_html'],
            array_map('hex2bin', $in['registered'])),
        'add_shortcode', 'remove_shortcode', 'remove_all_shortcodes', 'shortcode_exists' => wprs_registry_ops($in['ops']),
        'shortcode_atts' => wprs_shortcode_atts_case($in),
        default => throw new RuntimeException('Unknown shortcode golden function'),
    };
    $shortcode_tags = $saved;
    $expected = match ($function) {
        'add_shortcode', 'remove_shortcode', 'remove_all_shortcodes', 'shortcode_exists' =>
            ['log' => $value['log'], 'tags' => wprs_url_transport($value['tags']), 'calls' => $value['calls']],
        'shortcode_atts', 'do_shortcode_tag' => ['result' => wprs_url_transport($value['result']), 'calls' => $value['calls']],
        default => wprs_url_transport($value),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $expected];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/shortcodes.php::' . $function, 'cases' => $output]);
