<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Runs the real pinned WP_HTML_Processor and WP_HTML_Doctype_Info.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

class WPRS_Probe extends WP_HTML_Processor {
    public static function encoding(string $label) { return static::get_encoding($label); }
}

function wprs_hx($value) { return null === $value ? null : bin2hex($value); }

// Positional, to keep the golden compact:
// [type, name, tag, ns, closer, self_closing, depth, crumbs, text, comment_type, comment, attrs, classes, expects_closer, qname]
// Names and crumbs are ASCII by construction (the corpus only uses ASCII tag names).
function wprs_hp_state(WP_HTML_Processor $p): array {
    $names = $p->get_attribute_names_with_prefix('');
    $attrs = null;
    if (is_array($names)) {
        $attrs = [];
        foreach ($names as $name) {
            $value = $p->get_attribute($name);
            $attrs[] = [bin2hex($name), is_string($value) ? bin2hex($value) : $value];
        }
    }
    $classes = $p->class_list();
    if (null !== $classes) { $classes = array_map('bin2hex', iterator_to_array($classes, false)); }
    return [
        $p->get_token_type(), $p->get_token_name(), $p->get_tag(), $p->get_namespace(), $p->is_tag_closer(),
        $p->has_self_closing_flag(), $p->get_current_depth(), implode(' ', $p->get_breadcrumbs()),
        bin2hex($p->get_modifiable_text()), $p->get_comment_type(), wprs_hx($p->get_full_comment_text()), $attrs,
        $classes, $p->expects_closer(), $p->get_qualified_tag_name(),
    ];
}

function wprs_hp_error(WP_HTML_Processor $p): array {
    $e = $p->get_unsupported_exception();
    return [
        'error' => $p->get_last_error(),
        'exception' => null === $e ? null : [
            'message' => $e->getMessage(), 'token_name' => wprs_hx($e->token_name), 'token_at' => $e->token_at,
            'token' => bin2hex($e->token), 'open' => array_map('bin2hex', $e->stack_of_open_elements),
            'active' => array_map('bin2hex', $e->active_formatting_elements),
        ],
    ];
}

function wprs_hp_walk(?WP_HTML_Processor $p, int $limit = 100): ?array {
    if (null === $p) { return null; }
    $tokens = [];
    while (count($tokens) < $limit && $p->next_token()) { $tokens[] = wprs_hp_state($p); }
    return ['tokens' => $tokens, 'paused' => $p->paused_at_incomplete_token()] + wprs_hp_error($p);
}

function wprs_hp_query($query) {
    if (!is_array($query)) { return $query; }
    if (array_key_exists('breadcrumbs', $query)) { $query['breadcrumbs'] = $query['breadcrumbs']; }
    return $query;
}

function wprs_hp_case(array $in): array {
    $html = hex2bin($in['hex']);
    $out = [];
    $out['fragment'] = wprs_hp_walk(WP_HTML_Processor::create_fragment($html));
    if ($in['full']) {
        $out['full'] = wprs_hp_walk(WP_HTML_Processor::create_full_parser($html));
        $full = WP_HTML_Processor::create_full_parser($html);
        $out['full_serialize'] = wprs_hx($full->serialize());
    }
    $out['normalize'] = wprs_hx(WP_HTML_Processor::normalize($html));
    $p = WP_HTML_Processor::create_fragment($html);
    $out['serialize_started'] = null;
    $p->next_token();
    $out['serialize_started'] = wprs_hx($p->serialize());

    $p = WP_HTML_Processor::create_fragment($html);
    $matches = [];
    $query = wprs_hp_query($in['query']);
    while (count($matches) < 6 && $p->next_tag($query)) { $matches[] = wprs_hp_state($p); }
    $out['query'] = ['matches' => $matches] + wprs_hp_error($p);

    $out['api'] = [
        null === WP_HTML_Processor::create_fragment($html, '<div>'),
        null === WP_HTML_Processor::create_fragment($html, '<body>', 'ISO-8859-1'),
        null === WP_HTML_Processor::create_full_parser($html, 'ISO-8859-1'),
    ];

    $p = WP_HTML_Processor::create_fragment($html);
    $results = [];
    $index = 0;
    while ($index < 24 && $p->next_token()) {
        foreach ($in['ops'] as $op) {
            if ($op[0] !== $index) { continue; }
            $results[] = match ($op[1]) {
                'add_class' => $p->add_class($op[2]),
                'remove_class' => $p->remove_class($op[2]),
                'has_class' => $p->has_class($op[2]),
                'set_attribute' => $p->set_attribute($op[2], $op[3]),
                'remove_attribute' => $p->remove_attribute($op[2]),
            };
        }
        ++$index;
    }
    $out['edit'] = ['results' => $results, 'html' => bin2hex($p->get_updated_html())];

    // Seek only to bookmarks that exist: seeking to a missing one is a PHP warning path.
    $count = 0;
    $p = WP_HTML_Processor::create_fragment($html);
    while ($count < 100 && $p->next_token()) { ++$count; }
    $seek = ['count' => $count];
    if ($count > 0) {
        $from = $in['seek_from'] % $count;
        $to = $from + $in['seek_to'] % ($count - $from);
        $p = WP_HTML_Processor::create_fragment($html);
        $index = 0;
        $set = null;
        $before = null;
        while ($index <= $to && $p->next_token()) {
            if ($index === $from) { $set = $p->set_bookmark('a'); }
            $before = wprs_hp_state($p);
            ++$index;
        }
        $seek['set'] = $set;
        $seek['before'] = $before;
        if (true === $set) {
            $seek['has'] = $p->has_bookmark('a');
            $seek['result'] = $p->seek('a');
            $seek['after'] = wprs_hp_state($p);
            $more = [];
            while (count($more) < 3 && $p->next_token()) { $more[] = wprs_hp_state($p); }
            $seek['more'] = $more;
            $seek['released'] = $p->release_bookmark('a');
            $seek['has_after_release'] = $p->has_bookmark('a');
        }
        $seek += wprs_hp_error($p);
    }
    $out['seek'] = $seek;
    return $out;
}

function wprs_doctype_case(array $in): array {
    $info = WP_HTML_Doctype_Info::from_doctype_token(hex2bin($in['hex']));
    if (null === $info) { return ['info' => null]; }
    return ['info' => [
        'name' => wprs_hx($info->name), 'public' => wprs_hx($info->public_identifier),
        'system' => wprs_hx($info->system_identifier), 'mode' => $info->indicated_compatibility_mode,
    ]];
}

function wprs_text_case(array $in): array {
    $p = new WP_HTML_Tag_Processor(hex2bin($in['hex']));
    if ('html' !== $in['namespace']) { $p->change_parsing_namespace($in['namespace']); }
    $index = 0;
    $result = null;
    $reached = false;
    while ($p->next_token()) {
        if ($index === $in['index']) { $reached = true; break; }
        ++$index;
    }
    $out = ['reached' => $reached, 'type' => $p->get_token_type()];
    if ($reached) {
        $out['result'] = $p->set_modifiable_text(hex2bin(bin2hex($in['text'])));
        if (null !== $in['again']) { $out['again'] = $p->set_modifiable_text($in['again']); }
        $out['text'] = bin2hex($p->get_modifiable_text());
    }
    $out['html'] = bin2hex($p->get_updated_html());
    return $out;
}

$diagnostics = [];
add_action('doing_it_wrong_run', static function ($f, $m, $v) use (&$diagnostics) { $diagnostics[] = [$f, $m]; }, 10, 3);
add_action('wp_trigger_error_always_run', static function ($f, $m, $l) use (&$diagnostics) { $diagnostics[] = [$f, $m]; }, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');
add_filter('wp_trigger_error_trigger_error', '__return_false');

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $diagnostics = [];
    $warnings = [];
    set_error_handler(static function ($no, $str, $file, $line) use (&$warnings) { $warnings[] = $str; return true; });
    $value = match ($function) {
        'WP_HTML_Processor::next_token' => wprs_hp_case($in),
        'WP_HTML_Doctype_Info::from_doctype_token' => wprs_doctype_case($in),
        'WP_HTML_Tag_Processor::set_modifiable_text' => wprs_text_case($in),
        'WP_HTML_Processor::is_special' => [
            'special' => WP_HTML_Processor::is_special($in['name']),
            'void' => WP_HTML_Processor::is_void($in['name']),
            'encoding' => WPRS_Probe::encoding($in['label']),
        ],
    };
    restore_error_handler();
    if ('WP_HTML_Tag_Processor::set_modifiable_text' === $function) {
        $value['diagnostics'] = $diagnostics;
        $value['warnings'] = $warnings;
    }
    if ('WP_HTML_Processor::next_token' === $function) {
        $value['diagnostics'] = $diagnostics;
        $value['warnings'] = $warnings;
    }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => match ($function) {
        'WP_HTML_Doctype_Info::from_doctype_token' => 'wp-includes/html-api/class-wp-html-doctype-info.php::',
        'WP_HTML_Tag_Processor::set_modifiable_text' => 'wp-includes/html-api/class-wp-html-tag-processor.php::',
        default => 'wp-includes/html-api/class-wp-html-processor.php::',
    } . $function, 'cases' => $output]);
