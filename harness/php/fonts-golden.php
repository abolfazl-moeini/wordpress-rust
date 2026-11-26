<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs the pinned WP_Font_Utils, WP_Font_Face, WP_Font_Collection,
// WP_Font_Library and the parsing half of WP_Font_Face_Resolver.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

$GLOBALS['wprs_fo_notices'] = [];
add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) {
    $GLOBALS['wprs_fo_notices'][] = [$fn, $msg, $ver];
}, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

function fo_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[fo_in($k)] = fo_in($val);
    }
    return $array;
}

function fo_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, fo_out($item)];
        }
        return ['array' => $out];
    }
    if ($v instanceof WP_Error) {
        return ['wp_error' => [fo_out($v->get_error_code()), fo_out($v->get_error_message())]];
    }
    return $v;
}

function fo_notices(): array {
    $out = [];
    foreach ($GLOBALS['wprs_fo_notices'] as [$fn, $msg, $ver]) {
        $out[] = [fo_out($fn), fo_out($msg), fo_out($ver)];
    }
    $GLOBALS['wprs_fo_notices'] = [];
    return $out;
}

function fo_tmp(): string {
    return rtrim(wp_normalize_path(sys_get_temp_dir()), '/') . '/wprs-fonts';
}

function fo_expand($s) {
    return is_string($s) ? str_replace('__TMP__', fo_tmp(), $s) : $s;
}

function fo_scrub($v) {
    if (is_string($v)) { return str_replace(fo_tmp(), '__TMP__', $v); }
    if (is_array($v)) { return array_map('fo_scrub', $v); }
    return $v;
}

function fo_private(string $class, string $method) {
    $m = new ReflectionMethod($class, $method);
    return $m;
}

function fo_schema($node) {
    if (null === $node) { return null; }
    if (isset($node['fn'])) {
        return match ($node['fn']) {
            'sanitize_text_field' => 'sanitize_text_field',
            'sanitize_title' => 'sanitize_title',
            'sanitize_url' => 'sanitize_url',
            'strtoupper' => 'strtoupper',
            'font_family' => 'WP_Font_Utils::sanitize_font_family',
            'kebab' => static fn($value) => _wp_to_kebab_case(sanitize_title($value)),
            'src' => static fn($value) => is_array($value) ? array_map('sanitize_text_field', $value) : sanitize_text_field($value),
        };
    }
    $out = [];
    foreach ($node['array'] as [$k, $sub]) {
        $out[fo_in($k)] = fo_schema($sub);
    }
    return $out;
}

function fo_run_maybe_add_quotes($in) {
    return fo_out(fo_private('WP_Font_Utils', 'maybe_add_quotes')->invoke(null, fo_in($in['item'])));
}

function fo_run_sanitize_font_family($in) {
    return fo_out(WP_Font_Utils::sanitize_font_family(fo_in($in['value'])));
}

function fo_run_slug($in) {
    return fo_out(WP_Font_Utils::get_font_face_slug(fo_in($in['settings'])));
}

function fo_run_schema($in) {
    return fo_out(WP_Font_Utils::sanitize_from_schema(fo_in($in['tree']), fo_schema($in['schema'])));
}

function fo_run_mimes($in) {
    return fo_out(WP_Font_Utils::get_allowed_font_mime_types());
}

function fo_run_face($in) {
    $face = new WP_Font_Face();
    ob_start();
    $face->generate_and_print(fo_in($in['fonts']));
    $out = ob_get_clean();
    return ['output' => fo_out($out), 'notices' => fo_notices()];
}

function fo_run_collection($in) {
    $tmp = fo_tmp();
    wp_mkdir_p($tmp);
    $args = fo_in($in['args']);
    if (isset($in['file_content'])) {
        file_put_contents($tmp . '/collection.json', fo_in($in['file_content']));
    }
    if (isset($args['font_families']) && is_string($args['font_families'])) {
        $args['font_families'] = fo_expand($args['font_families']);
    }
    $scenario = $in['scenario'] ?? null;
    $sets = [];
    $filters = [];
    if (null !== $scenario) {
        $key = substr('wp_font_collection_url_' . fo_in($in['url']), 0, 167);
        if ('cached' === $scenario['kind']) {
            $cached = fo_in($scenario['data']);
            $filters[] = ["pre_site_transient_$key", static fn() => $cached];
        } else {
            $filters[] = ["pre_site_transient_$key", static fn() => false];
            $filters[] = ['pre_http_request', static function () use ($scenario) {
                if ('error' === $scenario['kind']) { return new WP_Error('http_request_failed', 'x'); }
                return ['headers' => [], 'body' => fo_in($scenario['body']), 'response' => ['code' => $scenario['code'], 'message' => ''], 'cookies' => [], 'filename' => null];
            }];
            add_action("set_site_transient_$key", static function ($value, $expiration) use (&$sets) {
                $sets[] = [fo_out($value), $expiration];
            }, 10, 2);
        }
        foreach ($filters as [$tag, $cb]) { add_filter($tag, $cb, 10, 3); }
    }
    global $wpdb;
    $wpdb->query('START TRANSACTION');
    $collection = new WP_Font_Collection(fo_in($in['slug']), $args);
    $first = $collection->get_data();
    $second = isset($in['twice']) && $in['twice'] ? $collection->get_data() : null;
    $wpdb->query('ROLLBACK');
    wp_cache_flush();
    foreach ($filters as [$tag, $cb]) { remove_filter($tag, $cb, 10); }
    @unlink($tmp . '/collection.json');
    return [
        'slug' => fo_out($collection->slug),
        'first' => fo_out(fo_scrub($first)),
        'second' => fo_out(fo_scrub($second)),
        'sets' => $sets,
        'notices' => fo_notices(),
    ];
}

function fo_run_library($in) {
    $library = new WP_Font_Library();
    $results = [];
    foreach ($in['ops'] as $op) {
        switch ($op['op']) {
            case 'register':
                $r = $library->register_font_collection(fo_in($op['slug']), fo_in($op['args']));
                $results[] = $r instanceof WP_Error ? ['err', fo_out($r->get_error_code()), fo_out($r->get_error_message())] : ['ok', fo_out($r->slug)];
                break;
            case 'unregister':
                $results[] = $library->unregister_font_collection(fo_in($op['slug']));
                break;
            case 'get':
                $r = $library->get_font_collection(fo_in($op['slug']));
                $results[] = null === $r ? null : fo_out($r->slug);
                break;
            case 'instance':
                $results[] = WP_Font_Library::get_instance() === WP_Font_Library::get_instance();
                break;
            case 'all':
                $results[] = fo_out(array_keys($library->get_font_collections()));
                break;
        }
    }
    return ['results' => $results, 'notices' => fo_notices()];
}

function fo_run_resolver($in) {
    $cb = static fn($url, $file) => 'https://example.test/theme/' . $file;
    add_filter('theme_file_uri', $cb, 10, 2);
    $r = fo_private('WP_Font_Face_Resolver', 'parse_settings')->invoke(null, fo_in($in['settings']));
    remove_filter('theme_file_uri', $cb, 10);
    return fo_out($r);
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'WP_Font_Utils::maybe_add_quotes' => fo_run_maybe_add_quotes($in),
        'WP_Font_Utils::sanitize_font_family' => fo_run_sanitize_font_family($in),
        'WP_Font_Utils::get_font_face_slug' => fo_run_slug($in),
        'WP_Font_Utils::sanitize_from_schema' => fo_run_schema($in),
        'WP_Font_Utils::get_allowed_font_mime_types' => fo_run_mimes($in),
        'WP_Font_Face::generate_and_print' => fo_run_face($in),
        'WP_Font_Collection::__construct' => fo_run_collection($in),
        'WP_Font_Library::register_font_collection' => fo_run_library($in),
        'WP_Font_Face_Resolver::parse_settings' => fo_run_resolver($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
$sources = [
    'WP_Font_Utils::maybe_add_quotes' => 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::sanitize_font_family' => 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::get_font_face_slug' => 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::sanitize_from_schema' => 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Utils::get_allowed_font_mime_types' => 'wp-includes/fonts/class-wp-font-utils.php',
    'WP_Font_Face::generate_and_print' => 'wp-includes/fonts/class-wp-font-face.php',
    'WP_Font_Collection::__construct' => 'wp-includes/fonts/class-wp-font-collection.php',
    'WP_Font_Library::register_font_collection' => 'wp-includes/fonts/class-wp-font-library.php',
    'WP_Font_Face_Resolver::parse_settings' => 'wp-includes/fonts/class-wp-font-face-resolver.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => $sources[$function] . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
