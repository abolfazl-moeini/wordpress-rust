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
