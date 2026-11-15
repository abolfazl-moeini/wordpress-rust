<?php
// Actual pinned wpdb methods; session-only probes never write persistent tables.
global $wpdb;
$cases = [];
$charsets = ['utf8', 'utf8mb4', '', 'latin1', 'UTF8', 'utf8mb3'];
$collations = ['', 'utf8_general_ci', 'utf8_unicode_ci', 'utf8mb4_unicode_ci',
    'utf8mb4_general_ci', 'utf8_bin', 'UTF8_general_ci', 'binary'];
foreach ($charsets as $charset) {
    foreach ($collations as $collate) {
        $cases[] = ['id' => sprintf('db-vector:charset:%04d', count($cases)),
            'function' => 'db_determine_charset', 'input' => [$charset, $collate],
            'expected' => $wpdb->determine_charset($charset, $collate)];
    }
}
$original = $wpdb->get_row('SELECT @@SESSION.sql_mode', ARRAY_N)[0];
$modes = ['NO_ZERO_DATE', 'ONLY_FULL_GROUP_BY', 'STRICT_TRANS_TABLES',
    'STRICT_ALL_TABLES', 'TRADITIONAL', 'ANSI', 'NO_ZERO_IN_DATE',
    'ERROR_FOR_DIVISION_BY_ZERO', 'NO_ENGINE_SUBSTITUTION', 'NO_AUTO_VALUE_ON_ZERO'];
try {
    for ($mask = 0; $mask < 1024; $mask++) {
        $requested = [];
        foreach ($modes as $bit => $mode) { if ($mask & (1 << $bit)) { $requested[] = $mode; } }
        // [''] explicitly sets an empty mode string, rather than triggering
        // set_sql_mode's empty-array fallback to the current connection modes.
        $wpdb->set_sql_mode($requested ?: ['']);
        $actual = $wpdb->get_row('SELECT @@SESSION.sql_mode', ARRAY_N)[0];
        $expected = $actual === '' ? [] : explode(',', $actual);
        sort($expected, SORT_STRING);
        $cases[] = ['id' => sprintf('db-vector:sql-mode:%04d', $mask),
            'function' => 'db_sql_modes', 'input' => implode(',', $requested),
            'expected' => $expected];
    }
} finally {
    $wpdb->query($wpdb->prepare('SET SESSION sql_mode = %s', $original));
}
$session = $wpdb->get_row('SELECT @@character_set_client AS `charset`, @@character_set_connection AS connection_charset, @@character_set_results AS results_charset, @@collation_connection AS `collate`, @@SESSION.sql_mode AS modes, VERSION() AS server_version', ARRAY_A);
if (!is_array($session)) { throw new RuntimeException('Database session oracle query failed: ' . $wpdb->last_error); }
$session['sql_modes'] = $session['modes'] === '' ? [] : explode(',', $session['modes']);
sort($session['sql_modes'], SORT_STRING);
unset($session['modes']);
file_put_contents($args[0], wp_json_encode(['reference_version' => get_bloginfo('version'),
    'source' => 'wp-includes/class-wpdb.php', 'session' => $session, 'cases' => $cases],
    JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($cases) . " database oracle vectors generated\n";
