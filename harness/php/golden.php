<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Uses the real pinned WordPress function, never hand-coded output.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$output = [];
foreach ($inputs['cases'] as $case) {
    $value = match ($inputs['function']) {
        'filter_block_content' => wprs_filter_blocks_golden($case['input']),
        'parse_blocks' => wprs_blocks_golden($case['input']),
        'wp_kses_data' => wprs_kses_data_golden($case['input']),
        'wp_kses_hair' => wprs_kses_hair_golden($case['input']),
        'WP_HTML_Decoder::decode' => wprs_html_decoder_golden($case['input']),
        'WP_HTML_Tag_Processor::next_token' => wprs_tag_processor_golden($case['input']),
        'do_blocks' => wprs_do_blocks_golden($case['input']),
        'wptexturize' => bin2hex(wptexturize(hex2bin($case['input']['hex']))),
        'ent2ncr' => bin2hex(ent2ncr(hex2bin($case['input']['hex']))),
        'convert_chars' => bin2hex(convert_chars(hex2bin($case['input']['hex']))),
        'wp_trim_words' => bin2hex(wp_trim_words(hex2bin($case['input']['hex']), $case['input']['num'], $case['input']['more'])),
        'convert_smilies' => wprs_smilies_golden($case['input']),
        'wpautop' => bin2hex(wpautop(hex2bin($case['input']['hex']), $case['input']['br'])),
        'shortcode_unautop' => bin2hex(shortcode_unautop(hex2bin($case['input']['hex']))),
        'capital_P_dangit' => bin2hex(capital_P_dangit(hex2bin($case['input']['hex']))),
        'wp_strip_all_tags', 'wp_pre_kses_less_than', '_sanitize_text_fields', 'sanitize_text_field', 'sanitize_textarea_field' => wprs_text_golden($inputs['function'], $case['input']),
        'esc_url', 'sanitize_url', 'esc_url_raw' => wprs_url_escape_golden($inputs['function'], $case['input']),
        '_deep_replace' => wprs_url_transport(_deep_replace(array_map('hex2bin', $case['input']['search']), hex2bin($case['input']['hex']))),
        'wp_kses_no_null' => wprs_url_transport(wp_kses_no_null(hex2bin($case['input']['hex']), ['slash_zero' => $case['input']['remove'] ? 'remove' : 'keep'])),
        'wp_kses_decode_entities' => wprs_url_transport(wp_kses_decode_entities(hex2bin($case['input']['hex']))),
        'wp_kses_bad_protocol', 'wp_kses_bad_protocol_once', 'wp_kses_bad_protocol_once2' => wprs_url_transport(($inputs['function'])(hex2bin($case['input']['hex']), $case['input']['allowed'], $case['input']['count'])),
        'wp_parse_url' => wprs_url_transport(wp_parse_url(hex2bin($case['input']['hex']), $case['input']['component'])),
        '_canonical_charset' => _canonical_charset($case['input']),
        '_wp_specialchars' => bin2hex(_wp_specialchars(hex2bin($case['input']['hex']), $case['input']['quote'], $case['input']['charset'], $case['input']['double'])),
        'esc_html', 'esc_attr' => wprs_escaping_golden($inputs['function'], $case['input']),
        'sanitize_email', 'is_email' => wprs_email_golden($inputs['function'], $case['input']),
        'wp_is_valid_utf8' => wp_is_valid_utf8(hex2bin($case['input'])),
        'wp_scrub_utf8' => bin2hex(wp_scrub_utf8(hex2bin($case['input']))),
        '_is_utf8_charset' => _is_utf8_charset($case['input']),
        'wp_kses_normalize_entities' => bin2hex(wp_kses_normalize_entities(hex2bin($case['input']['hex']), $case['input']['context'])),
        'valid_unicode' => valid_unicode($case['input']),
        'absint' => absint($case['input']),
        'wp_validate_boolean' => wp_validate_boolean($case['input']),
        default => throw new RuntimeException('Unknown golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $inputs['function'], 'reference' => match ($inputs['function']) { 'filter_block_content' => 'wp-includes/blocks.php::filter_block_content', 'parse_blocks' => 'wp-includes/blocks.php::parse_blocks', 'WP_HTML_Decoder::decode' => 'wp-includes/html-api/class-wp-html-decoder.php::WP_HTML_Decoder::decode', 'WP_HTML_Tag_Processor::next_token' => 'wp-includes/html-api/class-wp-html-tag-processor.php::WP_HTML_Tag_Processor::next_token', 'do_blocks' => 'wp-includes/blocks.php::do_blocks', 'wptexturize' => 'wp-includes/formatting.php::wptexturize', 'wpautop', 'capital_P_dangit', 'shortcode_unautop', 'ent2ncr', 'convert_chars', 'wp_trim_words', 'convert_smilies' => 'wp-includes/formatting.php::' . $inputs['function'], 'wp_is_valid_utf8', 'wp_scrub_utf8' => 'wp-includes/utf8.php::' . $inputs['function'], '_is_utf8_charset' => 'wp-includes/compat.php::_is_utf8_charset', 'wp_kses_data', 'wp_kses_hair', 'wp_kses_no_null', 'wp_kses_decode_entities', 'wp_kses_bad_protocol', 'wp_kses_bad_protocol_once', 'wp_kses_bad_protocol_once2', 'wp_kses_normalize_entities', 'valid_unicode' => 'wp-includes/kses.php::' . $inputs['function'], 'wp_parse_url' => 'wp-includes/http.php::wp_parse_url', '_canonical_charset' => 'wp-includes/functions.php::_canonical_charset', 'wp_strip_all_tags', 'wp_pre_kses_less_than', '_sanitize_text_fields', 'sanitize_text_field', 'sanitize_textarea_field', 'esc_url', 'sanitize_url', 'esc_url_raw', '_deep_replace', '_wp_specialchars', 'esc_html', 'esc_attr' => 'wp-includes/formatting.php::' . $inputs['function'], 'absint' => 'wp-includes/load.php::absint', 'wp_validate_boolean' => 'wp-includes/functions.php::wp_validate_boolean', 'sanitize_email' => 'wp-includes/formatting.php::sanitize_email', 'is_email' => 'wp-includes/formatting.php::is_email' }, 'cases' => $output]);
echo count($output) . " golden vectors generated\n";

function wprs_email_golden(string $function, array $input): array {
    $saved = $GLOBALS['wp_filter'];
    $calls = [];
    try {
        add_filter($function, static function ($value, $original, $context) use (&$calls, $input) {
            $calls[] = [$value, $original, $context];
            return array_key_exists('filter', $input) ? $input['filter'] : $value;
        }, 10, 3);
        $result = $function($input['email']);
        return ['result' => $result, 'calls' => $calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_escape_transport($value): array {
    return is_string($value) ? ['bytes' => bin2hex($value)] : ['value' => $value];
}
function wprs_escaping_golden(string $function, array $input): array {
    $saved = $GLOBALS['wp_filter'];
    $calls = [];
    try {
        $hook = $function === 'esc_attr' ? 'attribute_escape' : 'esc_html';
        add_filter($hook, static function ($safe, $original) use (&$calls, $input) {
            $calls[] = [wprs_escape_transport($safe), wprs_escape_transport($original)];
            return array_key_exists('filter', $input) ? $input['filter'] : $safe;
        }, 10, 2);
        $result = $function(array_key_exists('value', $input) ? $input['value'] : hex2bin($input['hex']));
        return ['result' => wprs_escape_transport($result), 'calls' => $calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_url_escape_golden(string $function, array $input): array {
    $saved = $GLOBALS['wp_filter']; $calls = [];
    try {
        add_filter('clean_url', static function ($value, $original, $context) use (&$calls, $input) {
            $calls[] = array_map('wprs_url_transport', [$value, $original, $context]);
            return array_key_exists('filter', $input) ? $input['filter'] : $value;
        }, 10, 3);
        $protocols = $input['protocols'];
        if (is_array($protocols)) { $protocols = (array) $protocols; }
        $result = $function(hex2bin($input['hex']), $protocols, $input['context']);
        return ['result' => wprs_url_transport($result), 'calls' => $calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_text_golden(string $function, array $input): array {
    $saved = $GLOBALS['wp_filter']; $calls = [];
    try {
        foreach (['esc_html', 'sanitize_text_field', 'sanitize_textarea_field'] as $hook) {
            add_filter($hook, static function ($value, $original) use (&$calls, $hook, $function, $input) {
                $calls[] = [$hook, wprs_url_transport($value), wprs_url_transport($original)];
                if ($hook === 'esc_html' && array_key_exists('escape_filter', $input)) { return $input['escape_filter']; }
                return $hook === $function && array_key_exists('filter', $input) ? $input['filter'] : $value;
            }, 10, 2);
        }
        $value = array_key_exists('value', $input) ? $input['value'] : hex2bin($input['hex']);
        $result = match ($function) {
            'wp_strip_all_tags', '_sanitize_text_fields' => $function($value, $input['flag']),
            default => $function($value),
        };
        return ['result' => wprs_url_transport($result), 'calls' => $calls,
                'strip' => is_string($value) ? bin2hex(strip_tags($value)) : null];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_html_decoder_golden(array $input): array {
    $text = hex2bin($input['hex']);
    $length = $input['length'];
    $reference = WP_HTML_Decoder::read_character_reference($input['context'], $text, $input['at'], $length);
    return [
        'data' => bin2hex(WP_HTML_Decoder::decode_text_node($text)),
        'attribute' => bin2hex(WP_HTML_Decoder::decode_attribute($text)),
        'decode' => bin2hex(WP_HTML_Decoder::decode($input['context'], $text)),
        'reference' => is_null($reference) ? null : bin2hex($reference),
        'length' => $length,
        'prefix' => WP_HTML_Decoder::attribute_starts_with($text, hex2bin($input['prefix']), $input['insensitive'] ? 'ascii-case-insensitive' : 'case-sensitive'),
        'point' => bin2hex(WP_HTML_Decoder::code_point_to_utf8_bytes($input['point'])),
    ];
}

function wprs_kses_hair_golden(array $input): array {
    $saved = $GLOBALS['wp_filter'];
    $calls = [];
    try {
        add_filter('wp_kses_uri_attributes', static function($names) use (&$calls, $input) {
            $calls[] = wprs_url_transport($names);
            return $input['uris'] ?? $names;
        });
        return ['result' => wprs_url_transport(wp_kses_hair(hex2bin($input['hex']), $input['allowed'])), 'calls' => $calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_kses_data_golden(array $input): array {
    $saved = array_map(static fn($hook) => clone $hook, $GLOBALS['wp_filter']);
    $calls = [];
    try {
        remove_all_filters('pre_kses');
        if (!empty($input['defaults'])) {
            add_filter('pre_kses', 'wp_pre_kses_less_than');
            add_filter('pre_kses', 'wp_pre_kses_block_attributes', 10, 3);
        }
        foreach (['kses_allowed_protocols' => 'protocols', 'pre_kses' => 'pre', 'wp_kses_allowed_html' => 'tags', 'wp_kses_uri_attributes' => 'uris'] as $hook => $field) {
            add_filter($hook, static function(...$args) use (&$calls, $input, $hook, $field) {
                $calls[] = [$hook, array_map('wprs_url_transport', $args)];
                return $input[$field] ?? $args[0];
            }, 10, 3);
        }
        $text = hex2bin($input['hex']);
        if (isset($input['context'])) {
            remove_all_filters($input['context']);
            add_filter($input['context'], static fn($text) => wp_kses_data($text));
            $result = apply_filters($input['context'], $text);
        } else { $result = wp_kses_data($text); }
        return ['result' => wprs_url_transport($result), 'calls' => $calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_blocks_golden(array $input): array {
    $saved = array_map(static fn($hook) => clone $hook, $GLOBALS['wp_filter']);
    $calls = [];
    try {
        add_filter('block_parser_class', static function($class) use (&$calls) {
            $calls[] = wprs_url_transport($class); return $class;
        });
        $text = hex2bin($input['hex']);
        $parsed = parse_blocks($text);
        $parser = new WP_Block_Parser();
        $direct = $parser->parse($text);
        $scanner = new WP_Block_Parser();
        $scanner->document = $text; $scanner->offset = 0; $scanner->output = []; $scanner->stack = [];
        $tokens = [];
        do { $tokens[] = wprs_url_transport($scanner->next_token()); } while ($scanner->proceed());
        return ['blocks' => wprs_url_transport($parsed), 'direct' => wprs_url_transport($direct),
            'serialized' => bin2hex(serialize_blocks($parsed)),
            'singles' => array_map(static fn($block) => bin2hex(serialize_block($block)), $parsed),
            'tokens' => $tokens, 'offset' => $scanner->offset,
            'attrs' => bin2hex(serialize_block_attributes($input['attrs'])),
            'name' => wprs_url_transport(strip_core_block_namespace($input['name'])), 'calls' => $calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_filter_blocks_golden(array $input): array {
    $saved = array_map(static fn($hook) => clone $hook, $GLOBALS['wp_filter']);
    $calls = [];
    try {
        // Callback registration is a separate port; these programs exercise the
        // block attribute helpers with explicit, observed KSES callbacks.
        remove_all_filters('pre_kses');
        foreach (['pre_kses','wp_kses_allowed_html','wp_kses_uri_attributes','block_parser_class'] as $hook) {
            add_filter($hook, static function(...$args) use (&$calls, $hook) {
                $calls[] = [$hook, array_map('wprs_url_transport', $args)]; return $args[0];
            }, 10, 3);
        }
        $context = $input['context']; $allowed = $input['allowed'];
        $text = hex2bin($input['hex']);
        $filtered = filter_block_content($text, $context, $allowed);
        $block = parse_blocks($text)[0];
        $direct = filter_block_kses($block, $context, $allowed);
        $value = filter_block_kses_value($input['value'], $context, $allowed, ['blockName'=>$input['block_name']]);
        return ['filtered'=>bin2hex($filtered), 'direct'=>wprs_url_transport($direct),
            'value'=>wprs_url_transport($value), 'calls'=>$calls];
    } finally { $GLOBALS['wp_filter'] = $saved; }
}

function wprs_tag_processor_token(WP_HTML_Tag_Processor $p): array {
    $names = $p->get_attribute_names_with_prefix('');
    $attrs = null;
    if (is_array($names)) {
        $attrs = [];
        foreach ($names as $name) {
            $value = $p->get_attribute($name);
            $attrs[] = [bin2hex($name), is_string($value) ? bin2hex($value) : $value];
        }
    }
    $classes = [];
    foreach ($p->class_list() ?? [] as $class) { $classes[] = bin2hex($class); }
    $comment = $p->get_full_comment_text();
    return ['type' => $p->get_token_type(), 'name' => $p->get_token_name(), 'tag' => $p->get_tag(),
        'closer' => $p->is_tag_closer(), 'self_closing' => $p->has_self_closing_flag(),
        'text' => bin2hex($p->get_modifiable_text()), 'comment_type' => $p->get_comment_type(),
        'comment' => null === $comment ? null : bin2hex($comment), 'attrs' => $attrs, 'classes' => $classes];
}
function wprs_tag_processor_golden(array $input): array {
    add_filter('doing_it_wrong_trigger_error', '__return_false');
    try {
        $p = new WP_HTML_Tag_Processor(hex2bin($input['hex']));
        $query = $input['query'];
        if (is_array($query)) { $query = array_filter($query, fn($v) => null !== $v); }
        $tokens = [];
        $index = 0;
        while ($index < 64 && (null === $query ? $p->next_token() : $p->next_tag($query))) {
            if ($input['subdivide']) { $p->subdivide_text_appropriately(); }
            $token = wprs_tag_processor_token($p);
            $results = [];
            foreach ($input['ops'][(string) $index] ?? [] as $op) {
                $results[] = match ($op[0]) {
                    'add_class' => $p->add_class($op[1]),
                    'remove_class' => $p->remove_class($op[1]),
                    'set_attribute' => $p->set_attribute($op[1], $op[2]),
                    'remove_attribute' => $p->remove_attribute($op[1]),
                    'set_modifiable_text' => in_array($p->get_token_type(), ['#text', '#comment'], true) ? $p->set_modifiable_text($op[1]) : 'skipped',
                    'set_bookmark' => $p->set_bookmark($op[1]),
                };
            }
            if ($results) {
                $token['results'] = $results;
                $token['after'] = wprs_tag_processor_token($p);
            }
            $tokens[] = $token;
            ++$index;
        }
        $out = ['tokens' => $tokens, 'paused' => $p->paused_at_incomplete_token(), 'html' => bin2hex($p->get_updated_html())];
        if (null !== $input['seek']) {
            $out['seek'] = $p->has_bookmark($input['seek']) ? ($p->seek($input['seek']) ? wprs_tag_processor_token($p) : false) : null;
        }
        return $out;
    } finally {
        remove_filter('doing_it_wrong_trigger_error', '__return_false');
    }
}

function wprs_do_blocks_golden(array $input): array {
    $styles = wp_styles();
    $saved = $styles->queue;
    $styles->queue = [];
    try {
        $html = do_blocks(hex2bin($input['hex']));
        return ['html' => bin2hex($html), 'styles' => array_values($styles->queue)];
    } finally {
        $styles->queue = $saved;
    }
}

function wprs_smilies_golden(array $input): string {
    $includes = static fn($url, $path) => 'https://example.test/wp-includes/' . $path;
    $site = static fn() => 'https://example.test';
    add_filter('includes_url', $includes, 10, 2);
    add_filter('site_url', $site);
    try {
        return bin2hex(convert_smilies(hex2bin($input['hex'])));
    } finally {
        remove_filter('includes_url', $includes, 10);
        remove_filter('site_url', $site);
    }
}
