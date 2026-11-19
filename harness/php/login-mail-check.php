<?php
// Private, disposable-fixture-only lost-password mail contract. Payloads hold
// reset keys and passwords; never echo them or pass them on the command line.
//
// Modes:
// - prove: each side emailed a fresh random reset key. Prove that each key
//   verifies against that side's stored user_activation_key and that both
//   were stored in the same second, then copy the reference's
//   user_activation_key to the target so the database comparison covers
//   every other column.
// - canonicalize: both sides stored a fresh salted hash of the new password;
//   prove each verifies and that they differ, then align the target's hash.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Mail contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
$user = get_user_by('login', $data['login']);
if (!$user) { throw new RuntimeException('Mail fixture user'); }
$id = (int)$user->ID;
$c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
$target->set_charset('utf8mb4');
$column = static function ($name) use ($wpdb, $target, $id) {
    return [
        'reference' => $wpdb->get_var($wpdb->prepare("SELECT $name FROM $wpdb->users WHERE ID = %d", $id)),
        'wprs' => $target->query("SELECT $name FROM wp_users WHERE ID = $id")->fetch_row()[0],
    ];
};
if ($mode === 'prove') {
    $stored = $column('user_activation_key');
    $verified = [];
    $times = [];
    foreach (['reference', 'wprs'] as $side) {
        $parts = explode(':', (string)$stored[$side], 2);
        $verified[$side] = count($parts) === 2 && ctype_digit($parts[0])
            && wp_verify_fast_hash($data['keys'][$side], $parts[1]);
        $times[$side] = (int)$parts[0];
    }
    $verified['same_second'] = $times['reference'] === $times['wprs'];
    $verified['distinct'] = $data['keys']['reference'] !== $data['keys']['wprs'];
    $verified['shape'] = (bool)preg_match('/^[A-Za-z0-9]{20}$/', $data['keys']['reference'])
        && (bool)preg_match('/^[A-Za-z0-9]{20}$/', $data['keys']['wprs']);
    $data['verified'] = $verified;
    $statement = $target->prepare('UPDATE wp_users SET user_activation_key=? WHERE ID=?');
    $statement->bind_param('si', $stored['reference'], $id);
    $statement->execute();
    $write();
    return;
}
if ($mode === 'canonicalize') {
    $stored = $column('user_pass');
    $password = $data['password'];
    $data['verified'] = [
        'reference' => wp_check_password($password, $stored['reference'], $id),
        'wprs' => wp_check_password($password, $stored['wprs'], $id),
        'distinct' => $stored['reference'] !== $stored['wprs'],
    ];
    $statement = $target->prepare('UPDATE wp_users SET user_pass=? WHERE ID=?');
    $statement->bind_param('si', $stored['reference'], $id);
    $statement->execute();
    $write();
    return;
}
throw new RuntimeException('Unknown mail contract mode');
