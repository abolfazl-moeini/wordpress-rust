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
function wprs_dump($ids) {
    global $wpdb;
    $p = $wpdb->prefix;
    $list = $ids ? implode(',', array_map('intval', $ids)) : '0';
    $queries = [
        "SELECT * FROM {$p}posts WHERE ID IN ($list) OR post_parent IN ($list) ORDER BY ID",
        "SELECT * FROM {$p}postmeta WHERE post_id IN ($list) OR post_id IN (SELECT ID FROM {$p}posts WHERE post_parent IN ($list)) ORDER BY meta_id",
        "SELECT * FROM {$p}term_relationships WHERE object_id IN ($list) ORDER BY object_id, term_taxonomy_id",
        "SELECT * FROM {$p}term_taxonomy ORDER BY term_taxonomy_id",
        "SELECT * FROM {$p}terms ORDER BY term_id",
    ];
    $out = [];
    foreach ($queries as $i => $sql) {
        $rows = $wpdb->get_results($sql, ARRAY_N);
        if (1 === $i) {
            // wprs stores arrays and objects in meta values as JSON, not PHP serialization.
            foreach ($rows as &$row) {
                if (is_serialized($row[3])) {
                    $row[3] = json_encode(unserialize($row[3]), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
                }
            }
            unset($row);
        }
        $out[] = wprs_url_transport($rows);
    }
    return $out;
}
function wprs_term_result($r) { return $r instanceof WP_Error ? ['__class' => 'WP_Error', 'errors' => $r->errors, 'error_data' => $r->error_data] : $r; }
function wprs_post_result($r) { return $r instanceof WP_Post ? true : $r; }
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
            'wp_trash_post' => wprs_post_result(wp_trash_post($a[0])),
            'wp_untrash_post' => wprs_post_result(wp_untrash_post($a[0])),
            'wp_delete_post' => wprs_post_result(wp_delete_post($a[0], $a[1] ?? false)),
            'set_post_type' => set_post_type($a[0], $a[1]),
            'add_ping' => add_ping($a[0], $a[1]),
            'update_attached_file' => (function () use ($a) {
                $f = static fn($u) => array_merge($u, ['basedir' => $a[2], 'error' => false]);
                add_filter('upload_dir', $f);
                try { return update_attached_file($a[0], $a[1]); } finally { remove_filter('upload_dir', $f); }
            })(),
            'wp_update_attachment_metadata' => wp_update_attachment_metadata($a[0], $a[1]),
            'delete_post_meta_by_key' => delete_post_meta_by_key($a[0]),
            'wp_set_post_terms' => wprs_term_result(wp_set_post_terms($a[0], $a[1], $a[2], $a[3] ?? false)),
            'wp_set_post_tags' => wprs_term_result(wp_set_post_tags($a[0], $a[1], $a[2] ?? false)),
            'wp_add_post_tags' => wprs_term_result(wp_add_post_tags($a[0], $a[1])),
            'wp_set_post_categories' => wprs_term_result(wp_set_post_categories($a[0], $a[1], $a[2] ?? false)),
            default => throw new RuntimeException('unknown call'),
        };
        $row['value'] = wprs_url_transport(wprs_plain($value));
        if ($wpdb->last_error) { $row = ['error' => 'database error']; }
    } catch (Throwable $error) {
        $row['error'] = 'php: ' . get_class($error);
    }
    restore_error_handler();
    if (isset($call['ids'])) { $row['dump'] = wprs_dump($call['ids']); }
    if ($notices) { $row['notices'] = $notices; }
    $out[] = $row;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE);
