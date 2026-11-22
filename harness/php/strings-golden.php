<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Calls the real pinned formatting.php string helpers.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
// seems_utf8() is deprecated; keep its notice out of the oracle output.
add_filter('deprecated_function_trigger_error', '__return_false');
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $text = isset($in['hex']) ? hex2bin($in['hex']) : null;
    $value = match ($function) {
        'trailingslashit', 'untrailingslashit', 'backslashit', 'sanitize_hex_color', 'sanitize_hex_color_no_hash',
        'maybe_hash_hex_color', 'seems_utf8', 'convert_invalid_entities' => wprs_url_transport($function($text)),
        'zeroise' => wprs_url_transport(zeroise(is_int($in['number']) ? $in['number'] : hex2bin($in['number']), $in['threshold'])),
        'wp_basename' => wprs_url_transport(wp_basename($text, hex2bin($in['suffix']))),
        'url_shorten' => wprs_url_transport(null === $in['length'] ? url_shorten($text) : url_shorten($text, $in['length'])),
        'remove_accents' => wprs_url_transport(remove_accents($text, $in['locale'])),
        'utf8_uri_encode' => wprs_url_transport(utf8_uri_encode($text, $in['length'], $in['ascii'])),
        'tag_escape', 'sanitize_mime_type', 'sanitize_locale_name' => wprs_strings_filtered($function, $text, $in['filter']),
        'wp_kses_hair_parse', 'wp_kses_attr_parse' => wprs_url_transport($function($text)),
        'wp_kses_one_attr' => wprs_url_transport(wp_kses_one_attr($text, hex2bin($in['element']))),
        'wp_kses_uri_attributes' => wprs_strings_uri_attributes($in),
        '_split_str_by_whitespace' => wprs_url_transport(_split_str_by_whitespace($text, $in['goal'])),
        'normalize_whitespace', 'wp_make_link_relative', 'sanitize_sql_orderby' => wprs_url_transport($function($text)),
        'wp_html_excerpt' => wprs_url_transport(wp_html_excerpt($text, $in['count'], null === $in['more'] ? null : hex2bin($in['more']))),
        'sanitize_key' => wprs_strings_filtered($function, $text, $in['filter']),
        'links_add_target' => wprs_url_transport(links_add_target($text, null === $in['target'] ? '_blank' : hex2bin($in['target']),
            null === $in['tags'] ? array('a') : $in['tags'])),
        'htmlentities2', 'get_url_in_content' => wprs_url_transport($function($text)),
        'wp_specialchars_decode' => wprs_url_transport(array_key_exists('quote_style', $in)
            ? wp_specialchars_decode($text, $in['quote_style']) : wp_specialchars_decode($text)),
        'esc_textarea', 'esc_xml', 'esc_js' => wprs_strings_filtered($function, $text, $in['filter']),
        'wp_rel_callback', 'wp_rel_nofollow_callback', 'wp_rel_nofollow', 'wp_rel_ugc' => wprs_strings_rel($function, $text, $in),
        'wp_slash', 'wp_unslash', 'stripslashes_deep', 'stripslashes_from_strings_only', 'urlencode_deep',
        'rawurlencode_deep', 'urldecode_deep', 'map_deep' => wprs_strings_deep($function, $in),
        default => throw new RuntimeException('Unknown string golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

function wprs_strings_filtered(string $function, string $text, ?string $filter): array {
    $calls = [];
    $observer = static function ($value, $original) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($value), wprs_url_transport($original)];
        return null === $filter ? $value : hex2bin($filter);
    };
    $hook = 'esc_js' === $function ? 'js_escape' : $function;
    add_filter($hook, $observer, 10, 2);
    $result = $function($text);
    remove_filter($hook, $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

// wp_internal_hosts() caches its first result in a static, so the fixed host
// list is installed before the first call; the instance's home host never shows.
function wprs_strings_rel(string $function, string $text, array $in) {
    static $hosts = false;
    if (!$hosts) {
        add_filter('wp_internal_hosts', static fn() => ['Internal.TEST', 'sub.internal.test', 'internal.test', '']);
        $hosts = true;
    }
    return wprs_url_transport(match ($function) {
        'wp_rel_callback' => wp_rel_callback(['<a ' . $text . '>', $text], hex2bin($in['rel'])),
        'wp_rel_nofollow_callback' => wp_rel_nofollow_callback(['<a ' . $text . '>', $text]),
        default => $function($text),
    });
}

// Inverse of wprs_url_transport for the deep-mapping inputs.
function wprs_strings_untransport($value) {
    if (is_array($value) && array_key_exists('bytes', $value)) { return hex2bin($value['bytes']); }
    if (is_array($value) && array_key_exists('array', $value)) {
        $result = [];
        foreach ($value['array'] as [$key, $item]) { $result[wprs_strings_untransport($key)] = wprs_strings_untransport($item); }
        return $result;
    }
    return $value;
}

// urlencode(null) and friends raise E_DEPRECATED on PHP 8.1+; the returned value
// is what is compared, so the notice is kept out of the oracle output.
function wprs_strings_deep(string $function, array $in) {
    $value = wprs_strings_untransport($in['value']);
    set_error_handler(static fn() => true, E_DEPRECATED);
    try {
        $result = 'map_deep' === $function ? map_deep($value, $in['callback']) : $function($value);
    } finally {
        restore_error_handler();
    }
    return wprs_url_transport($result);
}

function wprs_strings_uri_attributes(array $in): array {
    $calls = [];
    $observer = static function ($value) use (&$calls, $in) {
        $calls[] = wprs_url_transport($value);
        return array_key_exists('uris', $in) ? $in['uris'] : $value;
    };
    add_filter('wp_kses_uri_attributes', $observer, 10, 1);
    $result = wp_kses_uri_attributes();
    remove_filter('wp_kses_uri_attributes', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => (str_starts_with($function, 'wp_kses_') ? 'wp-includes/kses.php::' : 'wp-includes/formatting.php::') . $function, 'cases' => $output]);
