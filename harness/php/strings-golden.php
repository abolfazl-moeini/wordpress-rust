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
        'WP_Http::make_absolute_url' => wprs_strings_abs_url($in),
        'links_add_base_url', '_links_add_base' => wprs_strings_links_base($function, $in),
        'wp_parse_str' => wprs_strings_parse_str($text, $in['filter']),
        'sanitize_title_for_query' => wprs_strings_sanitize_title_query($text, $in['filter']),
        'balanceTags' => wprs_strings_balance_tags($text, $in['force'], $in['option']),
        'human_time_diff' => wprs_strings_human_time_diff($in['from'], $in['to'], $in['filter']),
        'wp_targeted_link_rel_callback' => wprs_strings_targeted_link_rel_cb($text, $in['filter']),
        'wp_targeted_link_rel' => wprs_strings_targeted_link_rel($text, $in['filter']),
        'sanitize_trackback_urls' => wprs_strings_filtered($function, $text, $in['filter']),
        'iso8601_timezone_to_offset' => wprs_url_transport(iso8601_timezone_to_offset($text)),
        'iso8601_to_datetime' => wprs_strings_iso8601_to_datetime($in),
        'format_to_edit' => wprs_strings_format_to_edit($text, $in['rich_text'], $in['filter']),
        'format_for_editor' => wprs_strings_format_for_editor($text, $in['default_editor'], $in['filter']),
        'wp_pre_kses_less_than_callback' => wprs_url_transport(wp_pre_kses_less_than_callback([$text])),
        '_wp_iso_convert' => wprs_url_transport(_wp_iso_convert(['=' . $text, $text])),
        'wp_iso_descrambler' => wprs_url_transport(wp_iso_descrambler($text)),
        '_wp_emoji_list' => wprs_url_transport(_wp_emoji_list($in['type'])),
        'wp_encode_emoji' => wprs_url_transport(wp_encode_emoji($text)),
        'wp_staticize_emoji' => wprs_strings_staticize_emoji($text, $in['emoji_url'], $in['emoji_ext']),
        'wp_staticize_emoji_for_email' => wprs_strings_staticize_emoji_email($in),
        'get_gmt_from_date', 'get_date_from_gmt' => wprs_strings_date_convert($function, $in),
        'wp_sprintf' => wprs_strings_wp_sprintf($in),
        'wp_sprintf_l' => wprs_strings_wp_sprintf_l($in),
        'sanitize_file_name' => wprs_strings_sanitize_file_name($text, $in),
        'esc_sql' => wprs_url_transport(esc_sql(wprs_strings_untransport($in['value']))),
        'wp_init_targeted_link_rel_filters' => wprs_url_transport(wp_init_targeted_link_rel_filters()),
        'wp_remove_targeted_link_rel_filters' => wprs_url_transport(wp_remove_targeted_link_rel_filters()),
        'wp_pre_kses_block_attributes' => wprs_url_transport(wp_pre_kses_block_attributes($text, $in['context'], $in['protocols'])),
        'wp_kses_version' => wprs_url_transport(wp_kses_version()),
        'wp_kses_stripslashes', 'wp_kses_html_error' => wprs_url_transport($function($text)),
        'wp_kses_array_lc' => wprs_url_transport(wp_kses_array_lc(wprs_strings_untransport($in['value']))),
        '_wp_add_global_attributes' => wprs_url_transport(_wp_add_global_attributes(wprs_strings_untransport($in['value']))),
        '_wp_kses_decode_entities_chr', '_wp_kses_decode_entities_chr_hexdec',
        'wp_kses_named_entities', 'wp_kses_xml_named_entities',
        'wp_kses_normalize_entities2', 'wp_kses_normalize_entities3' => wprs_url_transport($function(['', $text])),
        '_wp_kses_allow_note_mention_span' => wprs_url_transport(_wp_kses_allow_note_mention_span(
            wprs_strings_untransport($in['allowed']), $in['context'])),
        '_wp_kses_sanitize_note_mention_classes' => wprs_strings_sanitize_note_mention($text, $in),
        '_wp_kses_restricts_attribute_values' => wprs_url_transport(_wp_kses_restricts_attribute_values(
            wprs_strings_untransport($in['attrs']))),
        '_wp_kses_directive_binds_value_restricted_attribute' => wprs_url_transport(
            _wp_kses_directive_binds_value_restricted_attribute(hex2bin($in['directive']), wprs_strings_untransport($in['attrs']))),
        '_wp_kses_allow_pdf_objects' => wprs_strings_allow_pdf($in),
        'wp_kses_check_attr_val' => wprs_url_transport(wp_kses_check_attr_val(
            hex2bin($in['value']), hex2bin($in['vless']), hex2bin($in['checkname']), $in['checkvalue'])),
        'safecss_filter_attr' => wprs_strings_safecss($text, $in),
        'wp_kses_allowed_html' => wprs_strings_allowed_html($in),
        'wp_kses_hook' => wprs_strings_kses_hook($text, $in),
        'wp_kses_attr_check' => wprs_strings_attr_check($in),
        'wp_kses_attr' => wprs_url_transport(wp_kses_attr(
            hex2bin($in['element']), hex2bin($in['attr']), $in['context'], wp_allowed_protocols())),
        'wp_kses_split2' => wprs_url_transport(wp_kses_split2($text, $in['context'], wp_allowed_protocols())),
        '_wp_kses_split_callback' => wprs_strings_split_cb($text, $in['context']),
        'wp_kses_split' => wprs_url_transport(wp_kses_split($text, $in['context'], wp_allowed_protocols())),
        'wp_kses' => wprs_url_transport(wp_kses($text, $in['context'])),
        'wp_kses_post' => wprs_url_transport(wp_kses_post($text)),
        'wp_kses_post_deep' => wprs_url_transport(wp_kses_post_deep(wprs_strings_untransport($in['value']))),
        'wp_filter_kses' => wprs_strings_filter_kses($text, $in['context']),
        'wp_filter_post_kses' => wprs_url_transport(wp_filter_post_kses($text)),
        'wp_filter_nohtml_kses' => wprs_url_transport(wp_filter_nohtml_kses($text)),
        'kses_init_filters', 'kses_remove_filters', 'kses_init' => wprs_strings_kses_init($function, $in['unfiltered_html']),
        'antispambot' => (static function () use ($text, $in) {
            mt_srand($in['seed']);
            return wprs_url_transport(antispambot($text, $in['hex_encoding']));
        })(),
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

function wprs_strings_abs_url(array $in) {
    set_error_handler(static fn() => true, E_WARNING);
    try {
        return wprs_url_transport(WP_Http::make_absolute_url(hex2bin($in['rel']), hex2bin($in['base'])));
    } finally {
        restore_error_handler();
    }
}

function wprs_strings_links_base(string $function, array $in) {
    global $_links_add_base;
    set_error_handler(static fn() => true, E_WARNING);
    try {
        if ('_links_add_base' === $function) {
            $_links_add_base = hex2bin($in['base']);
            $m = ['', hex2bin($in['attr']), hex2bin($in['quote']), hex2bin($in['url'])];
            return wprs_url_transport(_links_add_base($m));
        }
        $content = hex2bin($in['hex']);
        $base = hex2bin($in['base']);
        return wprs_url_transport(null === $in['attrs'] ? links_add_base_url($content, $base)
            : links_add_base_url($content, $base, $in['attrs']));
    } finally {
        restore_error_handler();
    }
}

function wprs_strings_parse_str(string $text, $filter): array {
    $calls = [];
    $observer = static function ($value) use (&$calls, $filter) {
        $calls[] = wprs_url_transport($value);
        return null === $filter ? $value : wprs_strings_untransport($filter);
    };
    add_filter('wp_parse_str', $observer, 10, 1);
    set_error_handler(static fn() => true, E_WARNING);
    try {
        $parsed = [];
        wp_parse_str($text, $parsed);
    } finally {
        restore_error_handler();
        remove_filter('wp_parse_str', $observer, 10);
    }
    return ['result' => wprs_url_transport($parsed), 'calls' => $calls];
}

function wprs_strings_sanitize_title_query(string $text, $filter): array {
    $calls = [];
    $observer = static function ($title, $raw_title, $context) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($title), wprs_url_transport($raw_title), wprs_url_transport($context)];
        if (false === $filter) { return false; }
        return null === $filter ? $title : hex2bin($filter);
    };
    add_filter('sanitize_title', $observer, 10, 3);
    $result = sanitize_title_for_query($text);
    remove_filter('sanitize_title', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_balance_tags(string $text, bool $force, $option) {
    $opt_cb = static fn() => $option;
    add_filter('pre_option_use_balanceTags', $opt_cb, 10, 0);
    try {
        return wprs_url_transport(balanceTags($text, $force));
    } finally {
        remove_filter('pre_option_use_balanceTags', $opt_cb, 10);
    }
}

function wprs_strings_human_time_diff(int $from, int $to, ?string $filter): array {
    $calls = [];
    $observer = static function ($since, $diff, $f, $t) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($since), $diff, $f, $t];
        return null === $filter ? $since : hex2bin($filter);
    };
    add_filter('human_time_diff', $observer, 10, 4);
    $result = human_time_diff($from, $to);
    remove_filter('human_time_diff', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_targeted_link_rel_cb(string $inner, $filter): array {
    $calls = [];
    $observer = static function ($rel, $link_html) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($rel), wprs_url_transport($link_html)];
        if (false === $filter) { return false; }
        return null === $filter ? $rel : hex2bin($filter);
    };
    add_filter('wp_targeted_link_rel', $observer, 10, 2);
    $result = wp_targeted_link_rel_callback(['<a ' . $inner . '>', $inner]);
    remove_filter('wp_targeted_link_rel', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_targeted_link_rel(string $text, $filter): array {
    $calls = [];
    $observer = static function ($rel, $link_html) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($rel), wprs_url_transport($link_html)];
        if (false === $filter) { return false; }
        return null === $filter ? $rel : hex2bin($filter);
    };
    add_filter('wp_targeted_link_rel', $observer, 10, 2);
    $result = wp_targeted_link_rel($text);
    remove_filter('wp_targeted_link_rel', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_iso8601_to_datetime(array $in) {
    $tz_cb = static fn() => $in['tz_string'];
    $off_cb = static fn() => $in['gmt_offset'];
    add_filter('pre_option_timezone_string', $tz_cb, 10, 0);
    add_filter('pre_option_gmt_offset', $off_cb, 10, 0);
    try {
        return wprs_url_transport(iso8601_to_datetime(hex2bin($in['date']), hex2bin($in['timezone'])));
    } finally {
        remove_filter('pre_option_timezone_string', $tz_cb, 10);
        remove_filter('pre_option_gmt_offset', $off_cb, 10);
    }
}

function wprs_strings_format_to_edit(string $text, bool $rich_text, ?string $filter): array {
    $calls = [];
    $observer = static function ($content) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($content)];
        return null === $filter ? $content : hex2bin($filter);
    };
    add_filter('format_to_edit', $observer, 10, 1);
    $result = format_to_edit($text, $rich_text);
    remove_filter('format_to_edit', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_format_for_editor(string $text, ?string $default_editor, ?string $filter): array {
    $calls = [];
    $observer = static function ($value, $editor) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($value), wprs_url_transport($editor)];
        return null === $filter ? $value : hex2bin($filter);
    };
    add_filter('format_for_editor', $observer, 10, 2);
    $result = format_for_editor($text, $default_editor);
    remove_filter('format_for_editor', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_staticize_emoji(string $text, ?string $url, ?string $ext): array {
    $calls = [];
    $url_cb = static function ($v) use (&$calls, $url) {
        $calls[] = ['emoji_url', wprs_url_transport($v)];
        return null === $url ? $v : hex2bin($url);
    };
    $ext_cb = static function ($v) use (&$calls, $ext) {
        $calls[] = ['emoji_ext', wprs_url_transport($v)];
        return null === $ext ? $v : hex2bin($ext);
    };
    add_filter('emoji_url', $url_cb, 10, 1);
    add_filter('emoji_ext', $ext_cb, 10, 1);
    $result = wp_staticize_emoji($text);
    remove_filter('emoji_url', $url_cb, 10);
    remove_filter('emoji_ext', $ext_cb, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_staticize_emoji_email(array $in): array {
    $mail = ['to' => 'test@example.com'];
    if ($in['has_message']) {
        $mail['message'] = hex2bin($in['message']);
    }
    if ($in['has_headers']) {
        $mail['headers'] = $in['headers_is_array'] ? $in['headers'] : hex2bin($in['headers']);
    }
    $calls = [];
    $filter = $in['filter'];
    $cb = static function ($ct) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($ct)];
        return null === $filter ? $ct : hex2bin($filter);
    };
    add_filter('wp_mail_content_type', $cb, 10, 1);
    $result = wp_staticize_emoji_for_email($mail);
    remove_filter('wp_mail_content_type', $cb, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_date_convert(string $function, array $in) {
    $tz_cb = static fn() => $in['tz_string'];
    $off_cb = static fn() => $in['gmt_offset'];
    add_filter('pre_option_timezone_string', $tz_cb, 10, 0);
    add_filter('pre_option_gmt_offset', $off_cb, 10, 0);
    try {
        return wprs_url_transport($function(hex2bin($in['date']), $in['format']));
    } finally {
        remove_filter('pre_option_timezone_string', $tz_cb, 10);
        remove_filter('pre_option_gmt_offset', $off_cb, 10);
    }
}

function wprs_strings_wp_sprintf(array $in): array {
    $calls = [];
    $filter = $in['filter'];
    $observer = static function ($frag, $arg) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($frag), wprs_url_transport($arg)];
        return null === $filter ? $frag : hex2bin($filter);
    };
    add_filter('wp_sprintf', $observer, 20, 2);
    set_error_handler(static fn() => true, E_WARNING);
    try {
        $result = wp_sprintf(hex2bin($in['pattern']), ...$in['args']);
    } finally {
        restore_error_handler();
        remove_filter('wp_sprintf', $observer, 20);
    }
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_wp_sprintf_l(array $in): array {
    $calls = [];
    $delims = $in['delimiters'];
    $observer = static function ($l) use (&$calls, $delims) {
        $calls[] = wprs_url_transport($l);
        return null === $delims ? $l : $delims;
    };
    add_filter('wp_sprintf_l', $observer, 10, 1);
    $result = wp_sprintf_l(hex2bin($in['pattern']), $in['args']);
    remove_filter('wp_sprintf_l', $observer, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_sanitize_file_name(string $text, array $in): array {
    $calls = [];
    $chars_filter = $in['chars_filter'];
    $name_filter = $in['name_filter'];
    $chars_cb = static function ($chars, $raw) use (&$calls, $chars_filter) {
        $calls[] = ['sanitize_file_name_chars', wprs_url_transport($chars), wprs_url_transport($raw)];
        return null === $chars_filter ? $chars : $chars_filter;
    };
    $name_cb = static function ($name, $raw) use (&$calls, $name_filter) {
        $calls[] = ['sanitize_file_name', wprs_url_transport($name), wprs_url_transport($raw)];
        return null === $name_filter ? $name : hex2bin($name_filter);
    };
    add_filter('sanitize_file_name_chars', $chars_cb, 10, 2);
    add_filter('sanitize_file_name', $name_cb, 10, 2);
    $result = sanitize_file_name($text);
    remove_filter('sanitize_file_name_chars', $chars_cb, 10);
    remove_filter('sanitize_file_name', $name_cb, 10);
    return ['result' => wprs_url_transport($result), 'calls' => $calls];
}

function wprs_strings_sanitize_note_mention(string $text, array $in) {
    $has = has_filter('pre_comment_content', 'wp_filter_kses');
    if ($in['active'] && !$has) {
        add_filter('pre_comment_content', 'wp_filter_kses');
    } elseif (!$in['active'] && $has) {
        remove_filter('pre_comment_content', 'wp_filter_kses');
    }
    try {
        $arg = $in['non_string'] ? null : $text;
        return wprs_url_transport(_wp_kses_sanitize_note_mention_classes($arg));
    } finally {
        if ($has && !$in['active']) {
            add_filter('pre_comment_content', 'wp_filter_kses');
        } elseif (!$has && $in['active']) {
            remove_filter('pre_comment_content', 'wp_filter_kses');
        }
    }
}

function wprs_strings_allow_pdf(array $in) {
    $url = hex2bin($in['url']);
    $upload_url = hex2bin($in['upload_url']);
    $cb = static function ($uploads) use ($upload_url) {
        $uploads['url'] = $upload_url;
        return $uploads;
    };
    add_filter('upload_dir', $cb, 10, 1);
    try {
        return wprs_url_transport(_wp_kses_allow_pdf_objects($url));
    } finally {
        remove_filter('upload_dir', $cb, 10);
    }
}

function wprs_strings_safecss(string $text, array $in): array {
    $calls = [];
    $style_filter = $in['style_filter'];
    $allow_filter = $in['allow_filter'];
    $style_cb = static function ($attrs) use ($style_filter) {
        return null === $style_filter ? $attrs : $style_filter;
    };
    $allow_cb = static function ($allow, $test_str) use (&$calls, $allow_filter) {
        $calls[] = [$allow, wprs_url_transport($test_str)];
        return null === $allow_filter ? $allow : $allow_filter;
    };
    add_filter('safe_style_css', $style_cb, 10, 1);
    add_filter('safecss_filter_attr_allow_css', $allow_cb, 10, 2);
    try {
        $res = safecss_filter_attr($text);
    } finally {
        remove_filter('safe_style_css', $style_cb, 10);
        remove_filter('safecss_filter_attr_allow_css', $allow_cb, 10);
    }
    return ['result' => wprs_url_transport($res), 'calls' => $calls];
}

function wprs_strings_allowed_html(array $in): array {
    $calls = [];
    $mode = $in['filter_mode'];
    $cb = static function ($tags, $ctx) use (&$calls, $mode) {
        $calls[] = [wprs_url_transport($ctx), is_array($tags) && isset($tags['form'])];
        if ('add_input' === $mode && is_array($tags)) {
            $tags['input'] = ['type' => true];
        } elseif ('add_custom' === $mode && is_array($tags)) {
            $tags['x-widget'] = ['id' => true];
        }
        return $tags;
    };
    add_filter('wp_kses_allowed_html', $cb, 10, 2);
    try {
        $res = wp_kses_allowed_html($in['context']);
    } finally {
        remove_filter('wp_kses_allowed_html', $cb, 10);
    }
    return ['result' => wprs_url_transport($res), 'calls' => $calls];
}

function wprs_strings_kses_hook(string $text, array $in): array {
    $calls = [];
    $filter = $in['filter'];
    $cb = static function ($content, $html, $prots) use (&$calls, $filter) {
        $calls[] = [wprs_url_transport($content), wprs_url_transport($html), wprs_url_transport($prots)];
        return null === $filter ? $content : hex2bin($filter);
    };
    add_filter('pre_kses', $cb, 10, 3);
    try {
        $res = wp_kses_hook($text, $in['context'], $in['protocols']);
    } finally {
        remove_filter('pre_kses', $cb, 10);
    }
    return ['result' => wprs_url_transport($res), 'calls' => $calls];
}

function wprs_strings_attr_check(array $in): array {
    $name = hex2bin($in['name']);
    $value = hex2bin($in['value']);
    $whole = hex2bin($in['whole']);
    $vless = hex2bin($in['vless']);
    $element = hex2bin($in['element']);
    $allowed = wp_kses_allowed_html('post');
    $ok = wp_kses_attr_check($name, $value, $whole, $vless, $element, $allowed);
    return [
        'ok' => $ok,
        'name' => wprs_url_transport($name),
        'value' => wprs_url_transport($value),
        'whole' => wprs_url_transport($whole),
    ];
}

function wprs_strings_split_cb(string $text, $ctx) {
    global $pass_allowed_html, $pass_allowed_protocols;
    $pass_allowed_html = $ctx;
    $pass_allowed_protocols = wp_allowed_protocols();
    return wprs_url_transport(_wp_kses_split_callback([$text]));
}

function wprs_strings_filter_kses(string $text, string $ctx) {
    $cb = static fn($v) => wp_filter_kses($v);
    add_filter($ctx, $cb, 9999, 1);
    try {
        // Call via apply_filters on an isolated hook or when $ctx is current_filter
        global $wp_current_filter;
        $wp_current_filter[] = $ctx;
        try {
            return wprs_url_transport(wp_filter_kses($text));
        } finally {
            array_pop($wp_current_filter);
        }
    } finally {
        remove_filter($ctx, $cb, 9999);
    }
}

function wprs_strings_kses_init(string $function, bool $unfiltered): array {
    $cap_cb = static function ($allcaps) use ($unfiltered) {
        $allcaps['unfiltered_html'] = $unfiltered;
        return $allcaps;
    };
    add_filter('user_has_cap', $cap_cb, 10, 1);
    $prev_user = get_current_user_id();
    wp_set_current_user(1);
    try {
        kses_init_filters();
        $function();
        return [
            'title_save_pre' => has_filter('title_save_pre', 'wp_filter_kses'),
            'pre_comment_kses' => has_filter('pre_comment_content', 'wp_filter_kses'),
            'pre_comment_post_kses' => has_filter('pre_comment_content', 'wp_filter_post_kses'),
            'content_global_styles' => has_filter('content_save_pre', 'wp_filter_global_styles_post'),
            'content_filtered_global_styles' => has_filter('content_filtered_save_pre', 'wp_filter_global_styles_post'),
            'content_post_kses' => has_filter('content_save_pre', 'wp_filter_post_kses'),
            'excerpt_post_kses' => has_filter('excerpt_save_pre', 'wp_filter_post_kses'),
            'content_filtered_post_kses' => has_filter('content_filtered_save_pre', 'wp_filter_post_kses'),
        ];
    } finally {
        remove_filter('user_has_cap', $cap_cb, 10);
        wp_set_current_user($prev_user);
        kses_init();
    }
}

$kses_fns = [
    'wp_kses_hair_parse', 'wp_kses_attr_parse', 'wp_kses_one_attr', 'wp_kses_uri_attributes',
    'wp_kses_version', 'wp_kses_stripslashes', 'wp_kses_html_error', 'wp_kses_array_lc',
    '_wp_add_global_attributes', '_wp_kses_decode_entities_chr', '_wp_kses_decode_entities_chr_hexdec',
    'wp_kses_named_entities', 'wp_kses_xml_named_entities', 'wp_kses_normalize_entities2',
    'wp_kses_normalize_entities3', '_wp_kses_allow_note_mention_span', '_wp_kses_sanitize_note_mention_classes',
    '_wp_kses_restricts_attribute_values', '_wp_kses_directive_binds_value_restricted_attribute',
    '_wp_kses_allow_pdf_objects', 'wp_kses_check_attr_val', 'safecss_filter_attr',
    'wp_kses_allowed_html', 'wp_kses_hook', 'wp_kses_attr_check', 'wp_kses_attr',
    'wp_kses_split2', '_wp_kses_split_callback', 'wp_kses_split', 'wp_kses',
    'wp_kses_post', 'wp_kses_post_deep', 'wp_filter_kses', 'wp_filter_post_kses',
    'wp_filter_nohtml_kses', 'kses_init_filters', 'kses_remove_filters', 'kses_init',
];
$ref_file = in_array($function, $kses_fns, true) ? 'wp-includes/kses.php::'
    : ('WP_Http::make_absolute_url' === $function ? 'wp-includes/class-wp-http.php::' : 'wp-includes/formatting.php::');
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => $ref_file . $function, 'cases' => $output]);
