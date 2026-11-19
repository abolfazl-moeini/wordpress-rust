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
$credentials = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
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
if ($mode === 'site-oracle') {
    // Real wp_install() into side-by-side oracle_ tables of the same disposable
    // database, then a normalized comparison of all 12 tables. Configured to
    // match recorded deviations: no update-check cron (SPEC §6.21), external
    // HTTP blocked (permalink probe falls back to plain), no mail sent.
    require_once ABSPATH . 'wp-admin/includes/upgrade.php';
    require_once __DIR__ . '/stored-values.php';
    [, , , $url, $started, $password, $public, $rust_password] = $args;
    $read = static function ($table_prefix) use ($db) {
        $tables = [];
        foreach (['commentmeta' => 'meta_id', 'comments' => 'comment_ID', 'links' => 'link_id',
            'options' => 'option_id', 'postmeta' => 'meta_id', 'posts' => 'ID',
            'term_relationships' => 'object_id, term_taxonomy_id', 'term_taxonomy' => 'term_taxonomy_id',
            'termmeta' => 'meta_id', 'terms' => 'term_id', 'usermeta' => 'umeta_id', 'users' => 'ID'] as $table => $order) {
            $tables[$table] = $db->query("SELECT * FROM `{$table_prefix}{$table}` ORDER BY $order")->fetch_all(MYSQLI_ASSOC);
        }
        return $tables;
    };
    $actual = $read($prefix);
    $saved = [$wpdb, $GLOBALS['wp_object_cache'], $GLOBALS['wp_roles'] ?? null,
        $GLOBALS['wp_user_roles'] ?? null, $GLOBALS['wp_rewrite'] ?? null, wp_installing()];
    $filters = [['pre_http_request', static fn() => new WP_Error('wprs_blocked', 'External HTTP blocked')],
        ['pre_schedule_event', '__return_false']];
    // The new-site email is captured (mu-plugins/wprs-mail-capture.php) and
    // compared by the driver; its generated password is proven here.
    $mail_log = dirname(ABSPATH) . '/mail-reference.jsonl';
    try {
        $wpdb = new wpdb('wprs_test', $credentials['wprs_password'], $name, '127.0.0.1:3307');
        $wpdb->set_prefix('oracle_');
        $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
        $GLOBALS['wp_roles'] = null;
        $GLOBALS['wp_user_roles'] = null;
        $GLOBALS['wp_rewrite'] = new WP_Rewrite();
        foreach ($filters as [$hook, $callback]) { add_filter($hook, $callback); }
        wp_installing(true);
        $result = wp_install('Rust Site', 'admin', 'admin@example.test', (int) $public, '', $password);
        $captured = is_file($mail_log) ? array_filter(explode("\n", (string) file_get_contents($mail_log))) : [];
        $last = $captured ? json_decode(end($captured), true) : null;
        $sent_password = $password === '' ? $result['password'] : 'The password you chose during installation.';
        $mail_password = is_array($last) && (bool) preg_match('/\r?\nPassword: ' . preg_quote($sent_password, '/') . '\r?\n/', $last['message'] ?? '');
        $expected = $read('oracle_');
        $end = time();
        $clock_ok = $result['url'] === $url;
        $passwords_ok = true;
        $normalize = static function ($tables, $table_prefix, $decoder, $plain) use ($started, $end, &$clock_ok, &$passwords_ok) {
            $in_window = static function ($value) use ($started, $end) {
                $at = strtotime($value . ' UTC');
                return $at !== false && $at >= (int) $started && $at <= $end;
            };
            foreach ($tables as $table => &$rows) {
                foreach ($rows as &$row) {
                    foreach ($row as $column => &$value) {
                        if (is_string($value) && preg_match('/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/D', $value) && $value !== '0000-00-00 00:00:00') {
                            $clock_ok = $clock_ok && $in_window($value);
                            $value = 'clock-window';
                        }
                    }
                    unset($value);
                    if ($table === 'users') {
                        $passwords_ok = $passwords_ok && str_starts_with($row['user_pass'], '$wp$2y$10$')
                            && wp_check_password($plain, $row['user_pass']) && !wp_check_password($plain . 'x', $row['user_pass']);
                        $row['user_pass'] = 'verified';
                    }
                    if ($table === 'options') {
                        if ($row['option_name'] === $table_prefix . 'user_roles') { $row['option_name'] = 'PREFIX_user_roles'; }
                        if ($row['option_name'] === 'admin_email_lifespan') {
                            $at = (int) $row['option_value'] - 6 * MONTH_IN_SECONDS;
                            $clock_ok = $clock_ok && $at >= (int) $started && $at <= $end;
                            $row['option_value'] = 'clock-window';
                        } else { $row['option_value'] = $decoder($row['option_value']); }
                    }
                    if ($table === 'usermeta') {
                        if (str_starts_with($row['meta_key'], $table_prefix) && in_array(substr($row['meta_key'], strlen($table_prefix)), ['capabilities', 'user_level'], true)) {
                            $row['meta_key'] = 'PREFIX_' . substr($row['meta_key'], strlen($table_prefix));
                        }
                        $row['meta_value'] = $decoder($row['meta_value']);
                    }
                }
                unset($row);
            }
            return $tables;
        };
        $marker = array_values(array_filter($actual['options'], fn($row) => $row['option_name'] === 'wprs_db_version'));
        $marked = count($marker) === 1 && $marker[0]['option_value'] === '1' && $marker[0]['autoload'] === 'off'
            && (int) $marker[0]['option_id'] === max(array_map('intval', array_column($actual['options'], 'option_id')));
        $actual['options'] = array_values(array_filter($actual['options'], fn($row) => $row['option_name'] !== 'wprs_db_version'));
        $actual = $normalize($actual, $prefix, 'wprs_decode_stored', $rust_password);
        $expected = $normalize($expected, 'oracle_', 'maybe_unserialize', $result['password']);
        $differences = [];
        foreach ($expected as $table => $rows) {
            if ($rows !== $actual[$table]) { $differences[$table] = ['expected' => $rows, 'actual' => $actual[$table]]; }
        }
        $counts = array_map('count', $actual);
        echo json_encode(['passed' => $clock_ok && $passwords_ok && $marked && $mail_password && !$differences,
            'clock_in_range' => $clock_ok, 'passwords_verified' => $passwords_ok, 'marker_last' => $marked,
            'mail_password' => $mail_password,
            'rows' => $counts, 'differences' => $differences], JSON_THROW_ON_ERROR);
    } finally {
        foreach ($filters as [$hook, $callback]) { remove_filter($hook, $callback); }
        [$wpdb, $GLOBALS['wp_object_cache'], $GLOBALS['wp_roles'], $GLOBALS['wp_user_roles'], $GLOBALS['wp_rewrite'], $installing] = $saved;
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
