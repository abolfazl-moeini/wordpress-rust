<?php
// Short-lived schema oracle in a driver-created disposable database. Neither
// the installed reference nor the converted fixture is modified.
require_once ABSPATH . 'wp-admin/includes/schema.php';
$mode = $args[0];
$name = $args[1];
$prefix = $args[2];
if (!preg_match('/^wprs_schema_probe_[a-f0-9]+$/D', $name) || !preg_match('/^[a-zA-Z0-9_]*$/D', $prefix)) {
    throw new RuntimeException('Invalid schema probe identifiers');
}
$credentials = json_decode(file_get_contents(dirname(__DIR__) . '/.local/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$db = new mysqli('127.0.0.1', 'wprs_test', $credentials['wprs_password'], $name, 3307);
$db->set_charset('utf8mb4');
$db->query('SET SESSION sql_mode = ' . "'" . $db->real_escape_string($wpdb->get_var('SELECT @@SESSION.sql_mode')) . "'");
$inspect = static function () use ($db) {
    $result = [];
    foreach ($db->query('SHOW FULL TABLES')->fetch_all() as [$table, $type]) {
        if (!preg_match('/^[a-zA-Z0-9_]+$/D', $table)) { throw new RuntimeException('Invalid probe table'); }
        $result[$table] = ['type' => $type,
            'ddl' => $db->query("SHOW CREATE TABLE `$table`")->fetch_row()[1],
            'rows' => $db->query("SELECT * FROM `$table`")->fetch_all(MYSQLI_ASSOC)];
    }
    ksort($result);
    return $result;
};
if ($mode === 'lock') {
    if ((int) $db->query("SELECT GET_LOCK(SHA2(CONCAT('wprs-install:', DATABASE()), 256), 0)")->fetch_row()[0] !== 1) {
        throw new RuntimeException('Could not hold probe installer lock');
    }
    echo "locked\n";
    flush();
    fgets(STDIN);
    $db->query("SELECT RELEASE_LOCK(SHA2(CONCAT('wprs-install:', DATABASE()), 256))");
    return;
}
if ($mode === 'inspect') {
    echo json_encode($inspect(), JSON_THROW_ON_ERROR);
    return;
}
if ($mode === 'installer-oracle') {
    require_once ABSPATH . 'wp-admin/includes/upgrade.php';
    require_once __DIR__ . '/stored-values.php';
    $actual = $db->query("SELECT option_id, option_name, option_value, autoload FROM `{$prefix}options` ORDER BY option_id")->fetch_all(MYSQLI_ASSOC);
    $saved = [$wpdb, $GLOBALS['wp_object_cache'], $GLOBALS['wp_roles'] ?? null,
        $GLOBALS['wp_user_roles'] ?? null, wp_installing()];
    try {
        $wpdb = new wpdb('wprs_test', $credentials['wprs_password'], $name, '127.0.0.1:3307');
        $wpdb->set_prefix('oracle_');
        $db->query("CREATE TABLE oracle_options LIKE `{$prefix}options`");
        $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
        $GLOBALS['wp_roles'] = null;
        $GLOBALS['wp_user_roles'] = null;
        wp_installing(true);
        populate_options(['siteurl' => $args[3], 'home' => $args[3]]);
        populate_roles();
        $expected = $db->query('SELECT option_id, option_name, option_value, autoload FROM oracle_options ORDER BY option_id')->fetch_all(MYSQLI_ASSOC);
        $end = time();
        $clock_ok = true;
        $normalize = static function ($rows, $role_key, $decoder) use ($args, $end, &$clock_ok) {
            foreach ($rows as &$row) {
                if ($row['option_name'] === $role_key) { $row['option_name'] = 'PREFIX_user_roles'; }
                if ($row['option_name'] === 'admin_email_lifespan') {
                    $at = (int) $row['option_value'] - 6 * MONTH_IN_SECONDS;
                    $clock_ok = $clock_ok && $at >= (int) $args[4] && $at <= $end;
                    $row['option_value'] = 'clock-window';
                } else { $row['option_value'] = $decoder($row['option_value']); }
            }
            return $rows;
        };
        $actual = $normalize($actual, $prefix . 'user_roles', 'wprs_decode_stored');
        $expected = $normalize($expected, 'oracle_user_roles', 'maybe_unserialize');
        echo json_encode(['passed' => $clock_ok && $actual === $expected, 'clock_in_range' => $clock_ok,
            'rows' => count($actual), 'expected' => $expected, 'actual' => $actual], JSON_THROW_ON_ERROR);
    } finally {
        [$wpdb, $GLOBALS['wp_object_cache'], $GLOBALS['wp_roles'], $GLOBALS['wp_user_roles'], $installing] = $saved;
        wp_installing($installing);
        $db->close();
    }
    return;
}
if ($mode !== 'oracle') { throw new RuntimeException('Unknown schema probe mode'); }
$actual = $inspect();
$saved = [$wpdb->prefix, $wpdb->charset, $wpdb->collate];
try {
    $wpdb->set_prefix('oracle_');
    $resolved = $wpdb->determine_charset($args[3], $args[4]);
    $wpdb->charset = $resolved['charset'];
    $wpdb->collate = $resolved['collate'];
    $schema = wp_get_db_schema('all');
    foreach (explode(';', $schema) as $statement) {
        if (trim($statement) !== '') { $db->query($statement); }
    }
    $diffs = [];
    $expected_names = [];
    foreach ($wpdb->tables('all') as $suffix => $oracle_name) {
        $target = $prefix . $suffix;
        $expected_names[] = $target;
        $expected = $db->query("SHOW CREATE TABLE `$oracle_name`")->fetch_row()[1];
        // The tables live side by side. Only their CREATE TABLE identifier differs.
        $normalize = static fn($ddl) => preg_replace('/^CREATE TABLE `[^`]+`/', 'CREATE TABLE `TABLE`', $ddl, 1);
        if (!isset($actual[$target])) { $diffs[] = ['kind' => 'missing-table', 'table' => $target]; }
        elseif ($normalize($actual[$target]['ddl']) !== $normalize($expected)) {
            $diffs[] = ['kind' => 'schema', 'table' => $target,
                        'expected' => $expected, 'actual' => $actual[$target]['ddl']];
        }
        if (!empty($actual[$target]['rows'])) { $diffs[] = ['kind' => 'nonempty-table', 'table' => $target]; }
    }
    sort($expected_names);
    if (array_keys($actual) !== $expected_names) { $diffs[] = ['kind' => 'table-set']; }
    echo json_encode(['passed' => !$diffs, 'tables' => count($expected_names), 'differences' => $diffs], JSON_THROW_ON_ERROR);
} finally {
    [$original_prefix, $wpdb->charset, $wpdb->collate] = $saved;
    $wpdb->set_prefix($original_prefix);
    $db->close();
}
