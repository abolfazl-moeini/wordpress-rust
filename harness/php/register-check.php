<?php
// Private, disposable-fixture-only registration contract
// (wp-login.php?action=register). Payloads hold reset keys; never echo them.
//
// Modes:
// - enable: turn users_can_register on in the reference before the program's
//   fixture transfer.
// - prove: a registration stored a random password hash
//   (wp_generate_password( 12, false ), never shown) and emailed a random
//   reset key on each side. Prove each emailed key verifies against that
//   side's user_activation_key with the same timestamp, that the keys differ,
//   and that each user_pass is a fresh wp_hash_password() hash (the "$wp"
//   bcrypt form) distinct from the other side's. The plain password is never
//   observable, so the hash itself cannot be checked against it. Then copy
//   the reference's user_pass and user_activation_key to the target so the
//   database comparison covers every other column.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Registration contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode === 'enable') {
    update_option('users_can_register', '1');
    $write();
    return;
}
if ($mode !== 'prove') { throw new RuntimeException('Unknown registration contract mode'); }
$user = get_user_by('login', $data['login']);
if (!$user) { throw new RuntimeException('Registered user missing in the reference'); }
$id = (int)$user->ID;
$c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
$target->set_charset('utf8mb4');
$statement = $target->prepare('SELECT ID, user_pass, user_activation_key FROM wp_users WHERE user_login = ?');
$statement->bind_param('s', $data['login']);
$statement->execute();
$row = $statement->get_result()->fetch_assoc();
$verified = ['same_id' => is_array($row) && (int)$row['ID'] === $id];
$stored = [
    'reference' => ['pass' => $user->user_pass, 'key' => $user->user_activation_key],
    'wprs' => ['pass' => $row['user_pass'] ?? '', 'key' => $row['user_activation_key'] ?? ''],
];
$times = [];
foreach (['reference', 'wprs'] as $side) {
    $parts = explode(':', (string)$stored[$side]['key'], 2);
    $verified[$side . '_key'] = count($parts) === 2 && ctype_digit($parts[0])
        && wp_verify_fast_hash($data['keys'][$side], $parts[1]);
    $times[$side] = (int)$parts[0];
    $verified[$side . '_pass_shape'] = (bool)preg_match('#^\$wp\$2y\$10\$[./A-Za-z0-9]{53}$#', (string)$stored[$side]['pass']);
}
$verified['same_second'] = $times['reference'] === $times['wprs'];
$verified['distinct_keys'] = $data['keys']['reference'] !== $data['keys']['wprs'];
$verified['distinct_pass'] = $stored['reference']['pass'] !== $stored['wprs']['pass'];
$verified['key_shape'] = (bool)preg_match('/^[A-Za-z0-9]{20}$/', $data['keys']['reference'])
    && (bool)preg_match('/^[A-Za-z0-9]{20}$/', $data['keys']['wprs']);
$data['verified'] = $verified;
if ($verified['same_id']) {
    $statement = $target->prepare('UPDATE wp_users SET user_pass=?, user_activation_key=? WHERE ID=?');
    $statement->bind_param('ssi', $stored['reference']['pass'], $stored['reference']['key'], $id);
    $statement->execute();
}
$write();
