<?php
require_once __DIR__ . "/golden-output.php";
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
        foreach ($in['registered'] as $tag) { add_shortcode(hex2bin($tag), '__return_empty_string'); }
    }
    $value = match ($function) {
        'get_shortcode_regex' => get_shortcode_regex(array_map('hex2bin', $in['tagnames'])),
        'get_shortcode_atts_regex' => get_shortcode_atts_regex(),
        'shortcode_parse_atts', 'unescape_invalid_shortcodes', 'get_shortcode_tags_in_content',
        'strip_shortcodes' => $function($text),
        'has_shortcode' => has_shortcode($text, hex2bin($in['tag'])),
        default => throw new RuntimeException('Unknown shortcode golden function'),
    };
    $shortcode_tags = $saved;
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => wprs_url_transport($value)];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/shortcodes.php::' . $function, 'cases' => $output]);
