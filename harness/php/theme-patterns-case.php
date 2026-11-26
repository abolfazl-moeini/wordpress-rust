<?php
// Case runner for the WP_Theme pattern oracle; included by theme-patterns-golden.php and by the
// fresh PHP process that runs the development-mode cases.
$GLOBALS['wprs_tp_notices'] = [];
add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) {
    $GLOBALS['wprs_tp_notices'][] = [$fn, $msg, $ver];
}, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

function tp_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[tp_in($k)] = tp_in($val);
    }
    return $array;
}

function tp_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, tp_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function tp_root(): string {
    return rtrim(wp_normalize_path(sys_get_temp_dir()), '/') . '/wprs-theme-patterns';
}

function tp_rrmdir(string $dir): void {
    if (!is_dir($dir)) { return; }
    foreach (scandir($dir) as $item) {
        if ('.' === $item || '..' === $item) { continue; }
        is_dir("$dir/$item") ? tp_rrmdir("$dir/$item") : unlink("$dir/$item");
    }
    rmdir($dir);
}

function tp_scrub($s) {
    if (is_string($s)) { return preg_replace('/wprs-pat-\d+/', 'wprs-pat', str_replace(tp_root(), '__TMP__', $s)); }
    return $s;
}

function tp_notices(): array {
    $out = [];
    foreach ($GLOBALS['wprs_tp_notices'] as [$fn, $msg, $ver]) {
        $out[] = [tp_out($fn), tp_out(tp_scrub($msg)), tp_out($ver)];
    }
    $GLOBALS['wprs_tp_notices'] = [];
    return $out;
}

function tp_theme($in, $n) {
    $root = tp_root();
    $stylesheet = 'wprs-pat-' . $n;
    tp_rrmdir("$root/$stylesheet");
    wp_mkdir_p("$root/$stylesheet");
    if (null !== $in['style_css']) {
        file_put_contents("$root/$stylesheet/style.css", tp_in($in['style_css']));
    }
    foreach ($in['files'] as [$rel, $content]) {
        $path = "$root/$stylesheet/" . tp_in($rel);
        wp_mkdir_p(dirname($path));
        file_put_contents($path, tp_in($content));
    }
    return [new WP_Theme($stylesheet, $root), "$root/$stylesheet"];
}

function tp_run($function, $in, $n) {
    global $wpdb;
    [$theme, $dir] = tp_theme($in, $n);
    $hash = (new ReflectionProperty(WP_Theme::class, 'cache_hash'))->getValue($theme);
    $key = 'wp_theme_files_patterns-' . $hash;
    $sets = [];
    add_action("set_site_transient_$key", static function ($value, $expiration) use (&$sets) {
        $sets[] = [tp_out($value), $expiration];
    }, 10, 2);
    $filters = [];
    if (isset($in['ttl'])) { $ttl = $in['ttl']; $filters[] = ['wp_theme_files_cache_ttl', static fn() => $ttl]; }
    foreach ($filters as [$tag, $cb]) { add_filter($tag, $cb); }
    $wpdb->query('START TRANSACTION');
    $results = [];
    if ('WP_Theme::get_block_patterns' === $function) {
        foreach ($in['ops'] as $op) {
            if ('get' === $op) { $results[] = tp_out($theme->get_block_patterns()); }
            elseif ('delete' === $op) { $theme->delete_pattern_cache(); $results[] = null; }
            elseif ('read' === $op) {
                $m = new ReflectionMethod(WP_Theme::class, 'get_pattern_cache');
                $results[] = tp_out($m->invoke($theme));
            }
        }
    } else {
        $add = new ReflectionMethod(WP_Theme::class, 'cache_add');
        $get = new ReflectionMethod(WP_Theme::class, 'cache_get');
        foreach ($in['ops'] as $op) {
            if ('add' === $op['op']) { $results[] = $add->invoke($theme, tp_in($op['key']), tp_in($op['data'])); }
            else { $results[] = tp_out($get->invoke($theme, tp_in($op['key']))); }
        }
    }
    $wpdb->query('ROLLBACK');
    wp_cache_flush();
    foreach ($filters as [$tag, $cb]) { remove_filter($tag, $cb); }
    tp_rrmdir($dir);
    return ['results' => $results, 'sets' => $sets, 'notices' => tp_notices()];
}

