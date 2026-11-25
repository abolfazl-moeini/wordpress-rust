<?php
// post.php table readers oracle. Loads generated rows into connection-local
// temporary tables that shadow posts and postmeta, then runs each call and
// prints its transported result. Compared with `wprs post-api-check`.
require_once __DIR__ . '/golden-output.php';
global $wpdb;
$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$wpdb->suppress_errors(true);
foreach ($input['setup'] as $statement) {
    $wpdb->query(str_replace('{prefix}', $wpdb->prefix, $statement));
    if ($wpdb->last_error) {
        fwrite(STDERR, 'setup failed: ' . $wpdb->last_error . "\n");
        exit(1);
    }
}
function wprs_plain($v) {
    if (is_object($v)) {
        $o = ['__class' => get_class($v)];
        foreach (get_object_vars($v) as $k => $x) { $o[$k] = wprs_plain($x); }
        return $o;
    }
    if (is_array($v)) { return array_map('wprs_plain', $v); }
    return $v;
}
$outputs = ['OBJECT' => OBJECT, 'ARRAY_A' => ARRAY_A, 'ARRAY_N' => ARRAY_N];
$out = [];
foreach ($input['calls'] as $call) {
    wp_cache_flush();
    $a = $call['args'] ?? [];
    $notices = [];
    set_error_handler(function ($no, $str) use (&$notices) { $notices[] = $str; return true; });
    $row = [];
    $wpdb->last_error = '';
    try {
        $value = match ($call['fn']) {
            'get_posts' => get_posts($a[0] ?? null),
            'wp_get_recent_posts' => wp_get_recent_posts($a[0] ?? [], $outputs[$a[1] ?? 'ARRAY_A']),
            'get_children' => (function () use ($a, $outputs) {
                if (isset($a[2]) && $a[2] !== null) { $GLOBALS['post'] = (object) ['post_parent' => $a[2]]; }
                try { return get_children($a[0] ?? '', $outputs[$a[1] ?? 'OBJECT']); } finally { unset($GLOBALS['post']); }
            })(),
            'get_page_by_path' => get_page_by_path($a[0] ?? '', $outputs[$a[1] ?? 'OBJECT'], $a[2] ?? 'page'),
            'get_all_page_ids' => get_all_page_ids(),
            'get_available_post_mime_types' => $a ? get_available_post_mime_types($a[0]) : get_available_post_mime_types(),
            'wp_count_attachments' => wp_count_attachments($a[0] ?? ''),
            '_get_last_post_time' => _get_last_post_time($a[0] ?? '', $a[1] ?? 'date', $a[2] ?? 'any'),
            'get_lastpostdate' => get_lastpostdate($a[0] ?? 'server', $a[1] ?? 'any'),
            'get_lastpostmodified' => get_lastpostmodified($a[0] ?? 'server', $a[1] ?? 'any'),
            default => throw new RuntimeException('unknown call'),
        };
        $row['value'] = wprs_url_transport(wprs_plain($value));
        if ($wpdb->last_error) { $row = ['error' => 'database error']; }
    } catch (Throwable $error) {
        $row['error'] = 'php: ' . get_class($error);
    }
    restore_error_handler();
    if ($notices) { $row['notices'] = $notices; }
    $out[] = $row;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE);
