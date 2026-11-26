<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pinned wp-includes/template.php functions in isolated state.

$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function tpl_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    return $v;
}

function tpl_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, tpl_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function tpl_rm_rf($dir) {
    if (!is_dir($dir)) { return; }
    foreach (scandir($dir) as $item) {
        if ($item === '.' || $item === '..') { continue; }
        $p = "$dir/$item";
        if (is_dir($p)) { tpl_rm_rf($p); } else { @unlink($p); }
    }
    @rmdir($dir);
}

function tpl_mk_fixture(array $files, bool $subdir = false) {
    $root = sys_get_temp_dir() . '/wprs_tpl_' . uniqid('', true);
    mkdir($root, 0777, true);
    $child = $subdir ? "$root/themes/group/child" : "$root/child";
    $parent = "$root/parent";
    $compat = "$root/compat";
    @mkdir($child, 0777, true);
    @mkdir($parent, 0777, true);
    @mkdir($compat, 0777, true);
    foreach ($files as $rel) {
        $full = "$root/$rel";
        @mkdir(dirname($full), 0777, true);
        file_put_contents($full, "<?php \$GLOBALS['wprs_tpl_loaded'] .= 'LOADED:' . basename(__FILE__) . ';';\n");
    }
    return [$root, $child, $parent, $compat];
}

function tpl_norm(string $path, string $root): string {
    $real = realpath($root) ?: $root;
    $path = str_replace([$real, $root], '<ROOT>', $path);
    return $path;
}

function tpl_run_query($in) {
    [$root, $child, $parent, $compat] = tpl_mk_fixture($in['files'] ?? [], false);
    $saved_filter = $GLOBALS['wp_filter'];
    $saved_query = $GLOBALS['wp_query'];
    $saved_ss = $GLOBALS['wp_stylesheet_path'] ?? null;
    $saved_tp = $GLOBALS['wp_template_path'] ?? null;
    $saved_features = $GLOBALS['_wp_theme_features'] ?? [];
    $saved_pts = $GLOBALS['wp_post_types'] ?? [];

    $GLOBALS['wp_filter'] = [];
    unset($GLOBALS['_wp_theme_features']['block-templates']);
    $GLOBALS['wp_stylesheet_path'] = $child;
    $GLOBALS['wp_template_path'] = $parent;
    add_filter('stylesheet_directory', static fn() => $child);
    add_filter('template_directory', static fn() => $parent);
    add_filter('stylesheet', static fn() => 'child');
    add_filter('template', static fn() => 'parent');

    $saved_post = $GLOBALS['post'] ?? null;
    $GLOBALS['post'] = null;

    // Configure WP_Query stub based on the function being tested.
    $q = new WP_Query();
    $fn = $in['fn'];
    if (!empty($in['post_types'])) {
        $q->set('post_type', count($in['post_types']) === 1 ? $in['post_types'][0] : $in['post_types']);
    }
    if ($fn === 'get_post_type_archive_template') {
        $pt_obj = new WP_Post_Type('book', ['has_archive' => !empty($in['has_archive'])]);
        $GLOBALS['wp_post_types']['book'] = $pt_obj;
    }
    if ($fn === 'get_author_template' && !empty($in['author'])) {
        $u = new WP_User();
        $u->ID = (int) $in['author']['id'];
        $u->data = (object) ['ID' => $u->ID, 'user_nicename' => $in['author']['nicename']];
        $q->queried_object = $u;
        $q->queried_object_id = $u->ID;
    } elseif (in_array($fn, ['get_category_template', 'get_tag_template', 'get_taxonomy_template'], true) && !empty($in['term'])) {
        $t = new stdClass();
        $t->taxonomy = $in['term']['taxonomy'];
        $t->slug = $in['term']['slug'];
        $t->term_id = (int) $in['term']['id'];
        $q->queried_object = $t;
        $q->queried_object_id = $t->term_id;
    } elseif ($fn === 'get_page_template' || $fn === 'get_single_template' || $fn === 'get_embed_template') {
        $pid = (int) ($in['page_id'] ?? 10);
        $p = new WP_Post((object) [
            'ID' => $pid,
            'post_type' => $in['post_type'] ?? ($fn === 'get_page_template' ? 'page' : 'post'),
            'post_name' => $in['post_name'] ?? '',
        ]);
        $q->queried_object = $p;
        $q->queried_object_id = $pid;
        if ($pid > 0) {
            $GLOBALS['post'] = $p;
        }
        if (!empty($in['pagename'])) {
            $q->set('pagename', $in['pagename']);
        }
        $tpl_val = $in['page_tpl'] ?? '';
        add_filter('get_post_metadata', static function ($val, $obj_id, $meta_key) use ($tpl_val) {
            if ($meta_key === '_wp_page_template') {
                return $tpl_val;
            }
            return $val;
        }, 10, 3);
        if ($fn === 'get_embed_template') {
            $fmt = $in['post_format'] ?? '';
            add_filter('get_the_terms', static function ($terms, $post_id, $tax) use ($fmt) {
                if ($tax === 'post_format') {
                    if ($fmt === '') { return false; }
                    $t = new WP_Term((object) ['term_id' => 99, 'slug' => 'post-format-' . $fmt, 'taxonomy' => 'post_format']);
                    return [$t];
                }
                return $terms;
            }, 10, 3);
        }
    } elseif ($fn === 'get_attachment_template' && isset($in['mime']) && $in['mime'] !== null) {
        $p = new WP_Post((object) ['ID' => 20, 'post_type' => 'attachment', 'post_mime_type' => $in['mime']]);
        $q->queried_object = $p;
        $q->queried_object_id = 20;
    }
    $GLOBALS['wp_query'] = $q;

    $events = [];
    $type_map = [
        'get_query_template' => preg_replace('|[^a-z0-9-]+|', '', $in['type'] ?? ''),
        'get_index_template' => 'index',
        'get_404_template' => '404',
        'get_archive_template' => 'archive',
        'get_post_type_archive_template' => 'archive',
        'get_author_template' => 'author',
        'get_category_template' => 'category',
        'get_tag_template' => 'tag',
        'get_taxonomy_template' => 'taxonomy',
        'get_date_template' => 'date',
        'get_home_template' => 'home',
        'get_front_page_template' => 'frontpage',
        'get_privacy_policy_template' => 'privacypolicy',
        'get_page_template' => 'page',
        'get_search_template' => 'search',
        'get_single_template' => 'single',
        'get_embed_template' => 'embed',
        'get_singular_template' => 'singular',
        'get_attachment_template' => 'attachment',
    ];
    $tname = $type_map[$fn];
    foreach ($in['hooks'] ?? [] as $hk) {
        if ($hk === 'hierarchy') {
            add_filter("{$tname}_template_hierarchy", static function ($tpls) use (&$events) {
                $events[] = 'hierarchy:' . implode(',', $tpls);
                return $tpls;
            });
        } elseif ($hk === 'template') {
            add_filter("{$tname}_template", static function ($tpl, $type, $tpls) use (&$events, $root) {
                $events[] = 'template:' . $type . ':' . count($tpls);
                return $tpl === '' ? '' : $tpl . '#filtered';
            }, 10, 3);
        }
    }

    try {
        if ($fn === 'get_query_template') {
            $res = get_query_template($in['type'], $in['templates'] ?? []);
        } else {
            $res = $fn();
        }
        return [
            'template' => tpl_out(tpl_norm((string) $res, $root)),
            'events' => $events,
        ];
    } finally {
        $GLOBALS['wp_filter'] = $saved_filter;
        $GLOBALS['wp_query'] = $saved_query;
        $GLOBALS['post'] = $saved_post;
        $GLOBALS['wp_stylesheet_path'] = $saved_ss;
        $GLOBALS['wp_template_path'] = $saved_tp;
        $GLOBALS['_wp_theme_features'] = $saved_features;
        $GLOBALS['wp_post_types'] = $saved_pts;
        tpl_rm_rf($root);
    }
}

function tpl_run_locate($in) {
    $subdir = !empty($in['subdir']);
    $is_child = !empty($in['child_theme']);
    [$root, $child, $parent, $compat] = tpl_mk_fixture($in['files'] ?? [], $subdir);
    $saved_filter = $GLOBALS['wp_filter'];
    $saved_ss = $GLOBALS['wp_stylesheet_path'] ?? null;
    $saved_tp = $GLOBALS['wp_template_path'] ?? null;
    $GLOBALS['wp_filter'] = [];
    $GLOBALS['wprs_tpl_loaded'] = '';

    $ss_dir = $child;
    $tp_dir = $is_child ? $parent : $child;
    unset($GLOBALS['wp_stylesheet_path'], $GLOBALS['wp_template_path']);
    add_filter('stylesheet_directory', static fn() => $ss_dir);
    add_filter('template_directory', static fn() => $tp_dir);
    add_filter('stylesheet', static fn() => $subdir ? 'group/child' : 'child');
    add_filter('template', static fn() => $is_child ? 'parent' : ($subdir ? 'group/child' : 'child'));

    $events = [];
    add_action('wp_before_load_template', static function ($file, $once, $args) use (&$events, $root) {
        $events[] = ['before', tpl_norm($file, $root), $once, $args];
    }, 10, 3);
    add_action('wp_after_load_template', static function ($file, $once, $args) use (&$events, $root) {
        $events[] = ['after', tpl_norm($file, $root), $once, $args];
    }, 10, 3);

    try {
        if (!empty($in['check_allowed'])) {
            wp_set_template_globals();
            $allowed = [];
            foreach ($in['paths'] as $rel) {
                $allowed[] = _wp_is_template_path_allowed("$root/$rel");
            }
            return ['allowed' => $allowed];
        }
        $repeat = (int) ($in['repeat'] ?? 1);
        $located = '';
        for ($i = 0; $i < $repeat; $i++) {
            $located = locate_template($in['names'], !empty($in['load']), !empty($in['load_once']), $in['args'] ?? []);
        }
        // Only treat compat matches from real WP ABSPATH if not in our fixture.
        $norm = tpl_norm((string) $located, $root);
        if (str_starts_with($norm, ABSPATH . WPINC . '/theme-compat/')) {
            $norm = '<WP_COMPAT>/' . substr($norm, strlen(ABSPATH . WPINC . '/theme-compat/'));
        }
        return [
            'located' => tpl_out($norm),
            'loaded' => tpl_out($GLOBALS['wprs_tpl_loaded']),
            'events' => $events,
        ];
    } finally {
        $GLOBALS['wp_filter'] = $saved_filter;
        $GLOBALS['wp_stylesheet_path'] = $saved_ss;
        $GLOBALS['wp_template_path'] = $saved_tp;
        tpl_rm_rf($root);
    }
}

function tpl_run_enhancement($in) {
    $saved_filter = $GLOBALS['wp_filter'];
    $saved_mime = ini_get('default_mimetype');
    $GLOBALS['wp_filter'] = [];
    ini_set('default_mimetype', $in['mimetype']);

    $events = [];
    foreach ($in['hooks'] as $hk) {
        if ($hk === 'buffer') {
            add_filter('wp_template_enhancement_output_buffer', static function ($out, $orig) use (&$events) {
                $events[] = 'buffer:' . strlen($orig);
                return '<!--enhanced-->' . $out;
            }, 10, 2);
        } elseif ($hk === 'finalized') {
            add_action('wp_finalized_template_enhancement_output_buffer', static function ($out) use (&$events) {
                $events[] = 'finalized:' . strlen($out);
            });
        } elseif ($hk === 'started') {
            add_action('wp_template_enhancement_output_buffer_started', static function () use (&$events) {
                $events[] = 'started';
            });
        }
    }
    if ($in['should_override'] !== null) {
        $ov = (bool) $in['should_override'];
        add_filter('wp_should_output_buffer_template_for_enhancement', static fn() => $ov);
    }

    try {
        $body = tpl_in($in['output']);
        if ($in['mode'] === 'start') {
            $should = wp_should_output_buffer_template_for_enhancement();
            ob_start();
            $started = wp_start_template_enhancement_output_buffer();
            echo $body;
            if ($started) {
                ob_end_flush();
            }
            $captured = ob_get_clean();
            return [
                'should' => $should,
                'started' => $started,
                'out' => tpl_out($captured),
                'events' => $events,
            ];
        } else {
            $res = wp_finalize_template_enhancement_output_buffer($body, (int) $in['phase']);
            return [
                'out' => tpl_out($res),
                'events' => $events,
            ];
        }
    } finally {
        $GLOBALS['wp_filter'] = $saved_filter;
        ini_set('default_mimetype', $saved_mime);
    }
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'get_query_template' => tpl_run_query($in),
        'locate_template' => tpl_run_locate($in),
        'wp_finalize_template_enhancement_output_buffer' => tpl_run_enhancement($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/template.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
