<?php
// Harness-only setup for harness/admin_core_check.py (wp eval-file).
//
// seed-updates: fresh update_themes/update_plugins site transients that list
// every installed theme and plugin at its installed version, so the update
// checks themes.php and plugins.php run on load return before contacting
// wordpress.org (SPEC 6.21: wprs never does; this keeps the reference offline).
if (!defined('ABSPATH')) {
    throw new RuntimeException('Run through wp eval-file');
}
if (!str_starts_with(DB_NAME, 'wprs_reference')) {
    throw new RuntimeException('Admin core setup requires the disposable reference database');
}
$mode = $args[0] ?? '';
// nonces <user id> <logged_in cookie value> <action>...: nonces for actions no
// reference page prints, bound to that session (printed as JSON).
if ($mode === 'nonces') {
    $_COOKIE[LOGGED_IN_COOKIE] = $args[2];
    wp_set_current_user((int)$args[1]);
    $out = [];
    foreach (array_slice($args, 3) as $action) {
        $out[$action] = wp_create_nonce($action);
    }
    echo json_encode($out, JSON_THROW_ON_ERROR), "\n";
    return;
}
// mirror-pattern-caches: docs/DEVIATIONS.md, "Theme pattern file caches".
// Copies the reference's wp_theme_files_patterns-<md5(theme path)> site
// transients that the target lacks, converted to the JSON stored form, with
// their option IDs. Only the named disposable target database is changed.
if ($mode === 'mirror-pattern-caches') {
    $target_db = getenv('WPRS_TARGET_DB') ?: '';
    if (!preg_match('/^wprs_test(_[a-z0-9_]+)?$/D', $target_db)) {
        throw new RuntimeException('Unexpected target database name');
    }
    $shared = getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local';
    $c = json_decode(file_get_contents($shared . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
    mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
    $target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], $target_db, 3307);
    $target->set_charset('utf8mb4');
    require_once __DIR__ . '/stored-values.php';
    global $wpdb;
    $rows = $wpdb->get_results("SELECT option_id, option_name, option_value, autoload FROM {$wpdb->options} WHERE option_name LIKE '\\_site\\_transient\\_%wp\\_theme\\_files\\_patterns-%'", ARRAY_A);
    $copied = 0;
    foreach ($rows as $row) {
        $exists = $target->prepare('SELECT COUNT(*) FROM wp_options WHERE option_name = ?');
        $exists->bind_param('s', $row['option_name']);
        $exists->execute();
        if ($exists->get_result()->fetch_row()[0]) {
            continue;
        }
        $value = wprs_encode_stored(maybe_unserialize($row['option_value']));
        $insert = $target->prepare('INSERT INTO wp_options (option_id, option_name, option_value, autoload) VALUES (?, ?, ?, ?)');
        $insert->bind_param('isss', $row['option_id'], $row['option_name'], $value, $row['autoload']);
        $insert->execute();
        $copied++;
    }
    echo "mirrored $copied\n";
    return;
}
// revisions [lock]: posts with fixed-ID revisions for revision.php: post
// 9001 (word and line changes, an autosave, a current revision), page 9010
// (one revision, no title) and post 9020 (no current revision, newest is an
// autosave). `lock` adds an editor's current edit lock on 9001.
if ($mode === 'revisions') {
    $admin = get_users(['role' => 'administrator', 'orderby' => 'ID', 'number' => 1])[0]->ID;
    $editor = get_users(['role' => 'editor', 'orderby' => 'ID', 'number' => 1])[0]->ID;
    $p1 = "<!-- wp:paragraph -->\n<p>The quick brown fox jumps over the lazy dog.</p>\n<!-- /wp:paragraph -->\n\n"
        . "<!-- wp:paragraph -->\n<p>Second paragraph with café &amp; \"quotes\" and 'apostrophes'.</p>\n<!-- /wp:paragraph -->\n\n"
        . "<!-- wp:list -->\n<ul><li>one</li><li>two</li><li>1.0</li></ul>\n<!-- /wp:list -->";
    $p2 = "<!-- wp:paragraph -->\n<p>The quick red fox leaps over the lazy cat.</p>\n<!-- /wp:paragraph -->\n\n"
        . "<!-- wp:paragraph -->\n<p>Second paragraph with café &amp; \"quotes\" and 'apostrophes'.</p>\n<!-- /wp:paragraph -->\n\n"
        . "<!-- wp:paragraph -->\n<p>A   brand\tnew paragraph about naïve 日本 text_with_underscores.</p>\n<!-- /wp:paragraph -->\n\n"
        . "<!-- wp:list -->\n<ul><li>one</li><li>2</li><li>1</li></ul>\n<!-- /wp:list -->";
    $p3 = "Completely unrelated autosave text.\r\nWith a second line.";
    $p4 = "<!-- wp:paragraph -->\n<p>Second paragraph with café &amp; \"quotes\" and 'apostrophes'.</p>\n<!-- /wp:paragraph -->\n\n"
        . "<!-- wp:paragraph -->\n<p>The quick red fox leaps over the lazy cat.</p>\n<!-- /wp:paragraph -->\n\n"
        . "<!-- wp:paragraph -->\n<p>A brand new paragraph about naïve 日本 text_with_underscores.</p>\n<!-- /wp:paragraph -->";
    $posts = [
        [9001, 'post', 'publish', 0, '', $admin, 'Revision probe', $p4, '', '2025-01-10 09:00:00'],
        [9002, 'revision', 'inherit', 9001, '9001-revision-v1', $admin, 'Revision probe', $p1, '', '2025-01-08 09:00:00'],
        [9003, 'revision', 'inherit', 9001, '9001-revision-v1', $editor, 'Revision probe <em>draft</em>', $p2, 'An excerpt & more', '2025-01-09 09:00:00'],
        [9004, 'revision', 'inherit', 9001, '9001-autosave-v1', $admin, 'Revision probe', $p3, '', '2025-01-09 12:00:00'],
        [9005, 'revision', 'inherit', 9001, '9001-revision-v1', $admin, 'Revision probe', $p4, '', '2025-01-10 09:00:00'],
        [9010, 'page', 'publish', 0, '', $admin, '', 'Page body', '', '2024-06-01 10:00:00'],
        [9011, 'revision', 'inherit', 9010, '9010-revision-v1', $admin, '', 'Page body', '', '2024-06-01 10:00:00'],
        [9020, 'post', 'draft', 0, '', $editor, 'Draft probe', "Line one\nLine two", '', '2025-03-01 08:00:00'],
        [9021, 'revision', 'inherit', 9020, '9020-revision-v1', $editor, 'Draft probe', "Line one", '', '2025-02-01 08:00:00'],
        [9022, 'revision', 'inherit', 9020, '9020-autosave-v1', $editor, 'Draft probe', "Line one\nLine 2", '', '2025-02-02 08:00:00'],
    ];
    foreach ($posts as [$id, $type, $status, $parent, $name, $author, $title, $content, $excerpt, $date]) {
        $made = wp_insert_post(wp_slash([
            'import_id' => $id, 'post_type' => $type, 'post_status' => $status, 'post_parent' => $parent,
            'post_name' => $name, 'post_author' => $author, 'post_title' => $title, 'post_content' => $content,
            'post_excerpt' => $excerpt, 'post_date' => $date, 'post_date_gmt' => get_gmt_from_date($date),
        ]), true);
        if (is_wp_error($made) || $made !== $id) {
            throw new RuntimeException("Could not create post $id");
        }
    }
    // A revision's name is fixed after insert (wp_insert_post makes it unique).
    global $wpdb;
    foreach ($posts as [$id, $type, , , $name]) {
        if ($type === 'revision') {
            $wpdb->update($wpdb->posts, ['post_name' => $name], ['ID' => $id]);
            clean_post_cache($id);
        }
    }
    if (($args[1] ?? '') === 'lock') {
        update_post_meta(9001, '_edit_lock', time() . ':' . $editor);
    }
    echo "revisions\n";
    return;
}
// update-core: an update_core transient as a successful offline check leaves
// it, with a fixed last_checked time ahead of now (2100-01-01 UTC) so neither
// _maybe_update_core() nor update-core.php's own check stamps it again and the
// "Last checked" line is the same on both servers.
if ($mode === 'update-core') {
    $core = new stdClass();
    $core->updates = [];
    $core->version_checked = wp_get_wp_version();
    $core->last_checked = 4102444800;
    set_site_transient('update_core', $core);
    echo "update-core\n";
    return;
}
// mirror-dirsize-cache: NORMALISE.md, "Site Health directory sizes": the
// target must have written its own dirsize_cache rows; they take the
// reference's values (stored-values form). Only the named target database
// is changed.
if ($mode === 'mirror-dirsize-cache') {
    $target_db = getenv('WPRS_TARGET_DB') ?: '';
    if (!preg_match('/^wprs_test(_[a-z0-9_]+)?$/D', $target_db)) {
        throw new RuntimeException('Unexpected target database name');
    }
    $shared = getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local';
    $c = json_decode(file_get_contents($shared . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
    mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
    $target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], $target_db, 3307);
    $target->set_charset('utf8mb4');
    require_once __DIR__ . '/stored-values.php';
    global $wpdb;
    foreach (['_transient_dirsize_cache', '_transient_timeout_dirsize_cache'] as $name) {
        $row = $wpdb->get_row($wpdb->prepare("SELECT option_value FROM {$wpdb->options} WHERE option_name = %s", $name), ARRAY_A);
        $exists = $target->prepare('SELECT COUNT(*) FROM wp_options WHERE option_name = ?');
        $exists->bind_param('s', $name);
        $exists->execute();
        $count = $exists->get_result()->fetch_row()[0];
        if (!$row || !$count) {
            throw new RuntimeException("Both servers must have written $name");
        }
        $value = wprs_encode_stored(maybe_unserialize($row['option_value']));
        $update = $target->prepare('UPDATE wp_options SET option_value = ? WHERE option_name = ?');
        $update->bind_param('ss', $value, $name);
        $update->execute();
    }
    echo "mirrored dirsize_cache\n";
    return;
}
if ($mode !== 'seed-updates') {
    throw new RuntimeException('Unknown mode ' . $mode);
}
$themes = new stdClass();
$themes->last_checked = time();
$themes->checked = [];
foreach (wp_get_themes() as $theme) {
    $themes->checked[$theme->get_stylesheet()] = $theme->get('Version');
}
$themes->response = [];
$themes->no_update = [];
$themes->translations = [];
set_site_transient('update_themes', $themes);
require_once ABSPATH . 'wp-admin/includes/plugin.php';
$plugins = new stdClass();
$plugins->last_checked = time();
$plugins->checked = [];
foreach (get_plugins() as $file => $data) {
    $plugins->checked[$file] = $data['Version'];
}
$plugins->response = [];
$plugins->translations = [];
$plugins->no_update = [];
set_site_transient('update_plugins', $plugins);
echo "seeded\n";
