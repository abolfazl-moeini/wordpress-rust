<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pinned wp-includes/author-template.php and
// get_header/get_footer/get_sidebar in isolated state.

$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function at_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, at_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function at_rm_rf($dir) {
    if (!is_dir($dir)) { return; }
    foreach (scandir($dir) as $item) {
        if ($item === '.' || $item === '..') { continue; }
        $p = "$dir/$item";
        if (is_dir($p)) { at_rm_rf($p); } else { @unlink($p); }
    }
    @rmdir($dir);
}

function at_run_author_tags($in) {
    $saved_filter = $GLOBALS['wp_filter'];
    $saved_author = $GLOBALS['authordata'] ?? null;
    $saved_post = $GLOBALS['post'] ?? null;
    $saved_rewrite = $GLOBALS['wp_rewrite'];

    $GLOBALS['wp_filter'] = [];
    // Normalize home_url to https://example.test and plain permalinks for determinism.
    add_filter('home_url', static function ($url, $path) {
        return 'https://example.test/' . ltrim((string) $path, '/');
    }, 10, 2);
    $fake_rewrite = clone $GLOBALS['wp_rewrite'];
    $fake_rewrite->author_structure = '';
    $GLOBALS['wp_rewrite'] = $fake_rewrite;

    $deprecations = [];
    add_action('deprecated_argument_run', static function ($fn, $msg, $ver) use (&$deprecations) {
        $deprecations[] = [at_out((string) $fn), at_out((string) $msg), at_out((string) $ver)];
    }, 10, 3);
    add_filter('deprecated_argument_trigger_error', '__return_false');

    // Use real user 1 (admin) from the WP DB, cloning for clean deterministic fields.
    $real_user = get_userdata(1);
    $user_id = $real_user ? (int) $real_user->ID : 1;
    $orig_url = $real_user ? $real_user->user_url : '';
    if (!empty($in['has_author'])) {
        $u = clone $real_user;
        $u->data = clone $real_user->data;
        $u->data->display_name = 'Alice Writer';
        $u->data->user_nicename = 'alice';
        $u->data->user_email = 'alice@example.test';
        $u->data->user_login = 'alice';
        $u->data->user_url = !empty($in['has_url']) ? 'https://alice.example.test' : '';
        $GLOBALS['authordata'] = $u;
    } else {
        $GLOBALS['authordata'] = null;
    }

    // Use post 1 from WP DB
    $real_post = get_post(1);
    $GLOBALS['post'] = !empty($in['has_post']) ? $real_post : null;
    $has_edit_last = !empty($in['has_edit_last']);
    add_filter('get_post_metadata', static function ($val, $obj_id, $meta_key) use ($has_edit_last, $user_id) {
        if ($meta_key === '_edit_last') {
            return $has_edit_last ? (string) $user_id : '';
        }
        return $val;
    }, 10, 3);

    $events = [];
    foreach ($in['hooks'] as $hk) {
        if ($hk === 'the_author') {
            add_filter('the_author', static function ($name) use (&$events) {
                $events[] = 'the_author';
                return $name === '' ? '' : $name . ' (filtered)';
            });
        } elseif ($hk === 'the_author_link') {
            add_filter('the_author_link', static function ($link, $url) use (&$events) {
                $events[] = 'the_author_link:' . $url;
                return '[' . $link . ']';
            }, 10, 2);
        } elseif ($hk === 'the_author_posts_link') {
            add_filter('the_author_posts_link', static function ($link, $author, $title) use (&$events) {
                $events[] = 'the_author_posts_link:' . $title;
                return '{' . $link . '}';
            }, 10, 3);
        } elseif ($hk === 'the_modified_author') {
            add_filter('the_modified_author', static function ($name) use (&$events) {
                $events[] = 'the_modified_author';
                return $name . '!';
            });
        } elseif ($hk === 'is_multi_author') {
            add_filter('is_multi_author', static function ($val) use (&$events) {
                $events[] = 'is_multi_author:' . ($val ? '1' : '0');
                return !$val;
            });
        }
    }

    try {
        if (!empty($in['clear_cache'])) {
            __clear_multi_author_cache();
        }
        $a1 = get_the_author($in['deprecated']);
        ob_start();
        $a2 = the_author($in['deprecated'], (bool) $in['deprecated_echo']);
        $out_author = ob_get_clean();

        $mod = get_the_modified_author();
        ob_start();
        the_modified_author();
        $out_mod = ob_get_clean();

        ob_start();
        the_author_meta($in['meta_field']);
        $out_meta = ob_get_clean();

        $lnk = get_the_author_link((bool) $in['use_title_attr']);
        ob_start();
        the_author_link((bool) $in['use_title_attr']);
        $out_lnk = ob_get_clean();

        $cnt = get_the_author_posts();
        ob_start();
        the_author_posts();
        $out_cnt = ob_get_clean();

        $plnk = get_the_author_posts_link();
        ob_start();
        the_author_posts_link($in['deprecated']);
        $out_plnk = ob_get_clean();

        $multi = is_multi_author();
        if (!empty($in['clear_cache'])) {
            __clear_multi_author_cache();
        }
        $transient_after = get_transient('is_multi_author');

        return [
            'get_the_author' => at_out($a1),
            'the_author_ret' => at_out($a2),
            'the_author_out' => at_out($out_author),
            'get_the_modified_author' => $mod === null ? null : at_out($mod),
            'the_modified_author_out' => at_out($out_mod),
            'the_author_meta_out' => at_out($out_meta),
            'get_the_author_link' => at_out($lnk),
            'the_author_link_out' => at_out($out_lnk),
            'get_the_author_posts' => $cnt,
            'the_author_posts_out' => at_out($out_cnt),
            'get_the_author_posts_link' => at_out($plnk),
            'the_author_posts_link_out' => at_out($out_plnk),
            'is_multi_author' => $multi,
            'transient_cleared' => $transient_after === false,
            'events' => $events,
            'deprecations' => $deprecations,
            // Pass DB facts for Rust vector so it mirrors exact DB user/post state.
            'db_user1_display' => $real_user ? $real_user->display_name : '',
            'db_user1_post_count' => $real_post ? (int) count_user_posts($real_post->post_author, $real_post->post_type) : 0,
        ];
    } finally {
        $GLOBALS['wp_filter'] = $saved_filter;
        $GLOBALS['authordata'] = $saved_author;
        $GLOBALS['post'] = $saved_post;
        $GLOBALS['wp_rewrite'] = $saved_rewrite;
        delete_transient('is_multi_author');
    }
}

function at_run_list_authors($in) {
    $saved_filter = $GLOBALS['wp_filter'];
    $saved_rewrite = $GLOBALS['wp_rewrite'];
    $GLOBALS['wp_filter'] = [];
    add_filter('home_url', static function ($url, $path) {
        return 'https://example.test/' . ltrim((string) $path, '/');
    }, 10, 2);
    $fake_rewrite = clone $GLOBALS['wp_rewrite'];
    $fake_rewrite->author_structure = '';
    $fake_rewrite->feed_structure = '';
    $GLOBALS['wp_rewrite'] = $fake_rewrite;

    $events = [];
    foreach ($in['hooks'] as $hk) {
        if ($hk === 'wp_list_authors_args') {
            add_filter('wp_list_authors_args', static function ($qa, $pa) use (&$events) {
                $events[] = 'wp_list_authors_args:' . ($qa['orderby'] ?? '');
                return $qa;
            }, 10, 2);
        } elseif ($hk === 'pre_counts') {
            add_filter('pre_wp_list_authors_post_counts_query', static function ($counts, $pa) use (&$events) {
                $events[] = 'pre_counts';
                return [1 => 7];
            }, 10, 2);
        }
    }

    try {
        ob_start();
        $ret = wp_list_authors($in['args']);
        $echoed = ob_get_clean();
        $users = get_users(['orderby' => 'ID', 'order' => 'ASC']);
        $u_snap = [];
        foreach ($users as $u) {
            $u_snap[] = [
                'id' => (int) $u->ID,
                'user_login' => (string) $u->user_login,
                'user_nicename' => (string) $u->user_nicename,
                'display_name' => (string) $u->display_name,
                'first_name' => (string) $u->first_name,
                'last_name' => (string) $u->last_name,
            ];
        }
        return [
            'ret' => $ret === null ? null : at_out((string) $ret),
            'echoed' => at_out($echoed),
            'events' => $events,
        ];
    } finally {
        $GLOBALS['wp_filter'] = $saved_filter;
        $GLOBALS['wp_rewrite'] = $saved_rewrite;
    }
}

function at_run_header_footer_sidebar($in) {
    $root = sys_get_temp_dir() . '/wprs_hfs_' . uniqid('', true);
    $child = "$root/child";
    $parent = "$root/parent";
    mkdir($child, 0777, true);
    mkdir($parent, 0777, true);
    foreach ($in['files'] as $rel) {
        $full = "$root/$rel";
        @mkdir(dirname($full), 0777, true);
        file_put_contents($full, "<?php // template $rel\n");
    }

    $saved_filter = $GLOBALS['wp_filter'];
    $saved_ss = $GLOBALS['wp_stylesheet_path'] ?? null;
    $saved_tp = $GLOBALS['wp_template_path'] ?? null;
    $GLOBALS['wp_filter'] = [];
    unset($GLOBALS['wp_stylesheet_path'], $GLOBALS['wp_template_path']);
    add_filter('stylesheet_directory', static fn() => $child);
    add_filter('template_directory', static fn() => $parent);
    add_filter('stylesheet', static fn() => 'child');
    add_filter('template', static fn() => 'parent');

    $events = [];
    $fn = $in['fn'];
    add_action($fn, static function ($name, $args) use (&$events, $fn) {
        $events[] = [$fn, $name, $args];
    }, 10, 2);
    $real = realpath($root) ?: $root;
    $compat_prefix = ABSPATH . WPINC . '/theme-compat/';
    $loaded_files = [];
    add_action('wp_before_load_template', static function ($file, $once, $args) use (&$loaded_files, $real, $root, $compat_prefix) {
        $n = str_replace([$real, $root], '<ROOT>', $file);
        if (str_starts_with($n, $compat_prefix)) {
            $n = '<WP_COMPAT>/' . substr($n, strlen($compat_prefix));
        }
        $loaded_files[] = $n;
    }, 10, 3);

    try {
        ob_start();
        $res = $fn($in['name'], $in['args']);
        ob_end_clean();
        return [
            'found' => $res !== false,
            'loaded' => $loaded_files,
            'events' => $events,
        ];
    } finally {
        $GLOBALS['wp_filter'] = $saved_filter;
        $GLOBALS['wp_stylesheet_path'] = $saved_ss;
        $GLOBALS['wp_template_path'] = $saved_tp;
        at_rm_rf($root);
    }
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'get_the_author' => at_run_author_tags($in),
        'wp_list_authors' => at_run_list_authors($in),
        'get_header' => at_run_header_footer_sidebar($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

$src_file = $function === 'get_header' ? 'wp-includes/general-template.php' : 'wp-includes/author-template.php';
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => $src_file . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
