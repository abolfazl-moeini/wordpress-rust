<?php
// Fresh-install state parity for wp-admin/install.php (harness/install_check.py).
//
// The driver ran the same install.php requests against PHP (the installer
// probe site on its own empty database) and wprs (setup mode on another empty
// database). Mode compare reads all 12 tables of both, normalizes as
// `installer:fresh-site` does (schema-check.php site-oracle) and reports the
// differences:
// - DATETIME values must fall inside the run's wall-clock window;
// - each side's user_pass must verify (wp_check_password) against the
//   password that side used, and not against a different one;
// - stored options and meta are compared decoded (PHP serialization against
//   the wprs JSON storage codec, SPEC §5.3);
// - admin_email_lifespan is time() + 6 months on each side;
// - the wprs ownership marker must be the last option row and is removed.
// Neither probe database is modified.
require_once __DIR__ . '/stored-values.php';
[$mode, $reference_db, $target_db, $prefix, $started, $reference_plain, $wprs_plain] = $args;
// 'after-requests': requests followed the install. Options they added come
// after the wprs ownership marker, so their IDs are one higher than PHP's.
$after_requests = ($args[7] ?? '') === 'after-requests';
if ($mode !== 'compare') { throw new RuntimeException('Unknown install-check mode'); }
foreach ([$reference_db, $target_db] as $name) {
    if (!preg_match('/^wprs_install_probe_[a-z0-9]+_[a-f0-9]+$/D', $name)) { throw new RuntimeException('Invalid probe database name'); }
}
if (!preg_match('/^[a-zA-Z0-9_]+$/D', $prefix)) { throw new RuntimeException('Invalid probe table prefix'); }
$credentials = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$connect = static function ($user, $password, $name) {
    $db = new mysqli('127.0.0.1', $user, $password, $name, 3307);
    $db->set_charset('utf8mb4');
    return $db;
};
$reference = $connect('wprs_reference', $credentials['reference_password'], $reference_db);
$target = $connect('wprs_test', $credentials['wprs_password'], $target_db);
$read = static function ($db) use ($prefix) {
    $tables = [];
    $names = array_column($db->query('SHOW FULL TABLES')->fetch_all(), 0);
    sort($names);
    foreach (['commentmeta' => 'meta_id', 'comments' => 'comment_ID', 'links' => 'link_id',
        'options' => 'option_id', 'postmeta' => 'meta_id', 'posts' => 'ID',
        'term_relationships' => 'object_id, term_taxonomy_id', 'term_taxonomy' => 'term_taxonomy_id',
        'termmeta' => 'meta_id', 'terms' => 'term_id', 'usermeta' => 'umeta_id', 'users' => 'ID'] as $table => $order) {
        $tables[$table] = in_array($prefix . $table, $names, true)
            ? $db->query("SELECT * FROM `{$prefix}{$table}` ORDER BY $order")->fetch_all(MYSQLI_ASSOC) : [];
    }
    return [$names, $tables];
};
[$reference_names, $expected] = $read($reference);
[$target_names, $actual] = $read($target);
$end = time();
$clock_ok = true;
$passwords = ['reference' => true, 'wprs' => true];
$normalize = static function ($tables, $decoder, $plain, $side) use ($prefix, $started, $end, &$clock_ok, &$passwords) {
    $in_window = static function ($value) use ($started, $end) {
        $at = strtotime($value . ' UTC');
        return $at !== false && $at >= (int) $started && $at <= $end;
    };
    foreach ($tables as $table => &$rows) {
        foreach ($rows as &$row) {
            foreach ($row as $column => &$value) {
                if (is_string($value) && preg_match('/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/D', $value) && $value !== '0000-00-00 00:00:00') {
                    // Local times equal GMT: a fresh site's timezone is UTC+0.
                    $clock_ok = $clock_ok && $in_window($value);
                    $value = 'clock-window';
                }
            }
            unset($value);
            if ($table === 'users') {
                $passwords[$side] = $passwords[$side] && str_starts_with($row['user_pass'], '$wp$2y$10$')
                    && wp_check_password($plain, $row['user_pass']) && !wp_check_password($plain . 'x', $row['user_pass']);
                $row['user_pass'] = 'verified';
            }
            if ($table === 'options') {
                if ($row['option_name'] === 'admin_email_lifespan') {
                    $at = (int) $row['option_value'] - 6 * MONTH_IN_SECONDS;
                    $clock_ok = $clock_ok && $at >= (int) $started && $at <= $end;
                    $row['option_value'] = 'clock-window';
                } else { $row['option_value'] = $decoder($row['option_value']); }
            }
            if (in_array($table, ['usermeta', 'postmeta', 'commentmeta', 'termmeta'], true)) {
                $row['meta_value'] = $decoder($row['meta_value']);
            }
        }
        unset($row);
    }
    return $tables;
};
$marker = array_values(array_filter($actual['options'], fn($row) => $row['option_name'] === 'wprs_db_version'));
$marked = count($marker) === 1 && $marker[0]['option_value'] === '1' && $marker[0]['autoload'] === 'off'
    && ($after_requests || (int) $marker[0]['option_id'] === max(array_map('intval', array_column($actual['options'], 'option_id'))));
$actual['options'] = array_values(array_filter($actual['options'], fn($row) => $row['option_name'] !== 'wprs_db_version'));
if ($after_requests && $marked) {
    foreach ($actual['options'] as &$row) {
        if ((int) $row['option_id'] > (int) $marker[0]['option_id']) { $row['option_id'] = (string) ((int) $row['option_id'] - 1); }
    }
    unset($row);
}
$actual = $normalize($actual, 'wprs_decode_stored', $wprs_plain, 'wprs');
$expected = $normalize($expected, 'maybe_unserialize', $reference_plain, 'reference');
$differences = [];
foreach ($expected as $table => $rows) {
    if ($rows !== $actual[$table]) {
        $expected_rows = array_values(array_filter($rows, fn($row) => !in_array($row, $actual[$table], true)));
        $actual_rows = array_values(array_filter($actual[$table], fn($row) => !in_array($row, $rows, true)));
        $differences[$table] = ['expected_only' => $expected_rows, 'actual_only' => $actual_rows,
            'order_only' => !$expected_rows && !$actual_rows];
    }
}
$tables_ok = $reference_names === $target_names && count($target_names) === 12;
echo json_encode(['passed' => $clock_ok && !in_array(false, $passwords, true) && $marked && $tables_ok && !$differences,
    'clock_in_range' => $clock_ok, 'passwords_verified' => $passwords, 'marker_last' => $marked,
    'table_names_match' => $tables_ok, 'rows' => array_map('count', $actual), 'differences' => $differences], JSON_THROW_ON_ERROR);
$reference->close();
$target->close();
