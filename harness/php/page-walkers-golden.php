<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs the pinned Walker, Walker_Page, Walker_PageDropdown, emoji helpers and
// link-template helpers (theme file paths, edit_bookmark_link, comments navigation/pagination).
// Every case starts with an empty filter table and restores the real one afterwards, so the
// default core callbacks (wptexturize on the_title and the like) never leak in.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function pw_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[pw_in($k)] = pw_in($val);
    }
    return $array;
}

function pw_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, pw_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function pw_tmp(): string {
    return rtrim(wp_normalize_path(sys_get_temp_dir()), '/') . '/wprs-page-walkers';
}

function pw_scrub(string $s): string {
    return str_replace(pw_tmp(), '__TMP__', $s);
}

/** Runs $fn with an empty filter/action table; the real tables come back afterwards. */
function pw_isolated(callable $fn) {
    $saved = [$GLOBALS['wp_filter'] ?? [], $GLOBALS['wp_actions'] ?? [], $GLOBALS['wp_current_filter'] ?? [], $GLOBALS['current_screen'] ?? null];
    $GLOBALS['wp_filter'] = [];
    $GLOBALS['wp_actions'] = [];
    unset($GLOBALS['current_screen']);
    try {
        return $fn();
    } finally {
        [$GLOBALS['wp_filter'], $GLOBALS['wp_actions'], $GLOBALS['wp_current_filter']] = $saved;
        if (null === $saved[3]) { unset($GLOBALS['current_screen']); } else { $GLOBALS['current_screen'] = $saved[3]; }
    }
}

function pw_admin(bool $admin): void {
    if ($admin) {
        $GLOBALS['current_screen'] = new class {
            public function in_admin($context = null) { return true; }
        };
    } else {
        unset($GLOBALS['current_screen']);
    }
}

function pw_seed_pages(array $pages): array {
    $ids = [];
    foreach ($pages as $p) {
        $row = pw_in($p);
        $row += [
            'post_author' => 1, 'post_date' => '2024-01-02 03:04:05', 'post_date_gmt' => '2024-01-02 03:04:05',
            'post_content' => '', 'post_excerpt' => '', 'post_status' => 'publish', 'comment_status' => 'closed',
            'ping_status' => 'closed', 'post_password' => '', 'post_name' => 'p' . $row['ID'], 'to_ping' => '', 'pinged' => '',
            'post_modified' => '2024-01-02 03:04:05', 'post_modified_gmt' => '2024-01-02 03:04:05',
            'post_content_filtered' => '', 'post_parent' => 0, 'guid' => '', 'menu_order' => 0, 'post_type' => 'page',
            'post_mime_type' => '', 'comment_count' => 0, 'filter' => 'raw', 'post_title' => '',
        ];
        $post = new WP_Post((object) $row);
        wp_cache_set($post->ID, $post, 'posts');
        $ids[] = $post->ID;
    }
    return $ids;
}

function pw_unseed(array $ids): void {
    foreach ($ids as $id) { wp_cache_delete($id, 'posts'); }
}

function pw_run_walker_page($in) {
    return pw_isolated(function () use ($in) {
        $ids = pw_seed_pages($in['pages']);
        $permalinks = [];
        foreach ($in['pages'] as $p) {
            $row = pw_in($p);
            $permalinks[$row['ID']] = $row['permalink'] ?? ('https://example.test/?page_id=' . $row['ID']);
        }
        add_filter('page_link', static fn($link, $id) => $permalinks[$id] ?? $link, 10, 2);
        add_filter('pre_option_page_for_posts', static fn() => $in['page_for_posts']);
        add_filter('pre_option_timezone_string', static fn() => 'UTC');
        add_filter('pre_option_gmt_offset', static fn() => 0);
        foreach ($in['hooks'] ?? [] as $hook) {
            if ('css' === $hook) {
                add_filter('page_css_class', static fn($c, $page, $depth, $args, $cur) => array_merge($c, ["d$depth", $page->ID === 1 ? '' : 'x y']), 10, 5);
            } elseif ('css_strip' === $hook) {
                add_filter('page_css_class', static fn($c) => []);
            } elseif ('atts' === $hook) {
                add_filter('page_menu_link_attributes', static function ($a, $page) {
                    $a['title'] = 'T "' . $page->ID . '" & <b>';
                    $a['rel'] = 0;
                    $a['data-n'] = null;
                    $a['data-f'] = false;
                    $a['data-t'] = true;
                    $a['data-arr'] = ['x'];
                    unset($a['aria-current']);
                    return $a;
                }, 10, 2);
            } elseif ('title' === $hook) {
                add_filter('the_title', static fn($t, $id) => "[$t#$id]", 10, 2);
            }
        }
        $w = new Walker_Page();
        $args = pw_in($in['args']);
        $page_id = $in['page'];
        $page = get_post($page_id);
        $depth = $in['depth'];
        $out = '';
        if ('lvl' === $in['mode']) {
            $w->start_lvl($out, $depth, $args);
            $w->end_lvl($out, $depth, $args);
        } else {
            $w->start_el($out, $page, $depth, $args, $in['current']);
            $w->end_el($out, $page, $depth, $args);
        }
        pw_unseed($ids);
        return pw_out($out);
    });
}

function pw_run_dropdown($in) {
    return pw_isolated(function () use ($in) {
        $ids = pw_seed_pages($in['pages']);
        if (!empty($in['hook'])) {
            add_filter('list_pages', static fn($t, $page) => $t . '<' . $page->ID . '>&', 10, 2);
        }
        $w = new Walker_PageDropdown();
        $out = '';
        $w->start_el($out, get_post($in['page']), $in['depth'], pw_in($in['args']), 0);
        pw_unseed($ids);
        return pw_out($out);
    });
}

function pw_run_walker_base($in) {
    $w = new class extends Walker {};
    $out = pw_in($in['out']);
    $obj = (object) ['ID' => 5];
    $args = pw_in($in['args']);
    $w->start_lvl($out, $in['depth'], $args);
    $w->end_lvl($out, $in['depth'], $args);
    $w->start_el($out, $obj, $in['depth'], $args, 3);
    $w->end_el($out, $obj, $in['depth'], $args);
    return pw_out($out);
}

function pw_run_emoji_styles($in) {
    return pw_isolated(function () use ($in) {
        pw_admin($in['admin']);
        foreach ($in['hooked'] as [$action, $priority]) {
            add_action($action, 'print_emoji_styles', $priority);
        }
        $styles = wp_styles();
        $styles->remove('wp-emoji-styles');
        $styles->dequeue('wp-emoji-styles');
        wp_enqueue_emoji_styles();
        $css = null;
        $registered = $styles->registered['wp-emoji-styles'] ?? null;
        if ($registered && !empty($registered->extra['after'])) {
            $css = implode("\n", $registered->extra['after']);
        }
        $queued = in_array('wp-emoji-styles', $styles->queue, true);
        $result = [
            'css' => $css,
            'queued' => $queued,
            'wp' => false !== has_action('wp_print_styles', 'print_emoji_styles'),
            'admin' => false !== has_action('admin_print_styles', 'print_emoji_styles'),
        ];
        $styles->remove('wp-emoji-styles');
        $styles->dequeue('wp-emoji-styles');
        return pw_out($result);
    });
}

function pw_run_emoji_script($in) {
    // print_emoji_detection_script() keeps a function static, so each case runs in a fresh PHP process.
    $script = tempnam(sys_get_temp_dir(), 'wprs-emoji');
    file_put_contents($script, '<?php
define("WP_USE_THEMES", false);
require $argv[1] . "wp-load.php";
$in = json_decode($argv[2], true);
$GLOBALS["wp_filter"] = [];
$GLOBALS["wp_actions"] = [];
if ($in["admin"]) {
    $GLOBALS["current_screen"] = new class { public function in_admin($context = null) { return true; } };
}
for ($i = 0; $i < $in["did_footer"]; $i++) {
    do_action($in["admin"] ? "admin_print_footer_scripts" : "wp_print_footer_scripts");
}
ob_start();
print_emoji_detection_script();
ob_start();
$printed = "" !== ob_get_clean();
$out = ob_get_clean();
echo json_encode(["printed" => "" !== $out || $printed,
    "hooked_wp" => false !== has_action("wp_print_footer_scripts", "_print_emoji_detection_script"),
    "hooked_admin" => false !== has_action("admin_print_footer_scripts", "_print_emoji_detection_script")]);
');
    $cmd = escapeshellarg(PHP_BINARY) . ' ' . escapeshellarg($script) . ' ' . escapeshellarg(ABSPATH) . ' ' . escapeshellarg(json_encode($in));
    $raw = shell_exec($cmd . ' 2>/dev/null');
    unlink($script);
    $json = substr($raw, strpos($raw, '{'));
    return pw_out(json_decode($json, true, 512, JSON_THROW_ON_ERROR));
}

function pw_run_theme_path($in, $parent) {
    $tmp = pw_tmp();
    foreach ($in['existing'] as $rel) {
        $abs = $tmp . '/' . $rel;
        wp_mkdir_p(dirname($abs));
        file_put_contents($abs, 'x');
    }
    $result = pw_isolated(function () use ($in, $parent, $tmp) {
        $sheet = str_replace('__TMP__', $tmp, pw_in($in['stylesheet_dir']));
        $template = str_replace('__TMP__', $tmp, pw_in($in['template_dir']));
        add_filter('stylesheet_directory', static fn() => $sheet);
        add_filter('template_directory', static fn() => $template);
        if (!empty($in['hook'])) {
            add_filter($parent ? 'parent_theme_file_path' : 'theme_file_path', static fn($p, $f) => $p . '|' . $f, 10, 2);
        }
        $file = pw_in($in['file']);
        return pw_out(pw_scrub($parent ? get_parent_theme_file_path($file) : get_theme_file_path($file)));
    });
    foreach ($in['existing'] as $rel) { @unlink($tmp . '/' . $rel); }
    return $result;
}

function pw_run_bookmark($in) {
    return pw_isolated(function () use ($in) {
        $can = $in['can'];
        add_filter('map_meta_cap', static fn($caps, $cap) => 'manage_links' === $cap ? [$can ? 'exist' : 'do_not_allow'] : $caps, 10, 2);
        add_filter('admin_url', static fn($url, $path) => 'https://example.test/wp-admin/' . $path, 10, 2);
        if (!empty($in['hook'])) {
            add_filter('edit_bookmark_link', static fn($l, $id) => $l . "<!--$id-->", 10, 2);
        }
        $bookmark = (object) ['link_id' => $in['id'], 'link_url' => 'https://example.org/'];
        ob_start();
        $ret = edit_bookmark_link(pw_in($in['link']), pw_in($in['before']), pw_in($in['after']), $bookmark);
        $out = ob_get_clean();
        return pw_out($out . (null === $ret ? '' : '?'));
    });
}

function pw_comment_nav_env($in): void {
    $GLOBALS['wp_query'] = new WP_Query();
    $q = $GLOBALS['wp_query'];
    $q->is_singular = $in['singular'];
    $q->query_vars['cpage'] = $in['cpage'];
    $q->max_num_comment_pages = $in['pages'];
    add_filter('get_comments_pagenum_link', static fn($r) => 'https://example.test/p/' . $r);
    add_filter('pre_option_timezone_string', static fn() => 'UTC');
}

function pw_nav_template_hook($in): void {
    if (!empty($in['template_hook'])) {
        add_filter('navigation_markup_template', static fn($t, $c) => '<nav data-c="%1$s" aria="%4$s"><i>%2$s</i>%3$s</nav>', 10, 2);
    }
}

function pw_run_comments_navigation($in) {
    $saved_query = $GLOBALS['wp_query'] ?? null;
    $result = pw_isolated(function () use ($in) {
        pw_comment_nav_env($in);
        pw_nav_template_hook($in);
        if (!empty($in['prev_attr'])) {
            add_filter('previous_comments_link_attributes', static fn() => 'class="p"');
            add_filter('next_comments_link_attributes', static fn() => 'class="n"');
        }
        $args = pw_in($in['args']);
        if ($in['echo']) {
            ob_start();
            the_comments_navigation($args);
            $out = ob_get_clean();
        } else {
            $out = get_the_comments_navigation($args);
        }
        return pw_out($out);
    });
    $GLOBALS['wp_query'] = $saved_query;
    return $result;
}

function pw_run_comments_pagination($in) {
    $saved_query = $GLOBALS['wp_query'] ?? null;
    $result = pw_isolated(function () use ($in) {
        pw_comment_nav_env($in);
        pw_nav_template_hook($in);
        add_filter('paginate_links_output', static fn($r, $args) => $in['empty_links']
            ? ($in['empty_links'] === 'zero' ? '0' : '')
            : '<links type=' . ($args['type'] ?? '?') . ' class=' . ($args['class'] ?? '?') . ' srt=' . ($args['screen_reader_text'] ?? '?') . ' echo=' . var_export($args['echo'] ?? '?', true) . '>', 10, 2);
        $args = pw_in($in['args']);
        if ($in['echo']) {
            ob_start();
            the_comments_pagination($args);
            $out = ob_get_clean();
        } else {
            $out = get_the_comments_pagination($args);
        }
        return pw_out($out);
    });
    $GLOBALS['wp_query'] = $saved_query;
    return $result;
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'Walker::start_el' => pw_run_walker_base($in),
        'Walker_Page::start_el' => pw_run_walker_page($in),
        'Walker_PageDropdown::start_el' => pw_run_dropdown($in),
        'wp_enqueue_emoji_styles' => pw_run_emoji_styles($in),
        'print_emoji_detection_script' => pw_run_emoji_script($in),
        'get_theme_file_path' => pw_run_theme_path($in, false),
        'get_parent_theme_file_path' => pw_run_theme_path($in, true),
        'edit_bookmark_link' => pw_run_bookmark($in),
        'get_the_comments_navigation' => pw_run_comments_navigation($in),
        'get_the_comments_pagination' => pw_run_comments_pagination($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
$sources = [
    'Walker::start_el' => 'wp-includes/class-wp-walker.php',
    'Walker_Page::start_el' => 'wp-includes/class-walker-page.php',
    'Walker_PageDropdown::start_el' => 'wp-includes/class-walker-page-dropdown.php',
    'wp_enqueue_emoji_styles' => 'wp-includes/formatting.php',
    'print_emoji_detection_script' => 'wp-includes/formatting.php',
    'get_theme_file_path' => 'wp-includes/link-template.php',
    'get_parent_theme_file_path' => 'wp-includes/link-template.php',
    'edit_bookmark_link' => 'wp-includes/link-template.php',
    'get_the_comments_navigation' => 'wp-includes/link-template.php',
    'get_the_comments_pagination' => 'wp-includes/link-template.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => $sources[$function] . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
