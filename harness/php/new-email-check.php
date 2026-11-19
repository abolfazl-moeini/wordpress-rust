<?php
// Private, disposable-fixture-only profile email change contract
// (profile.php update -> send_confirmation_on_profile_email()).
//
// Mode prove: each side stored a fresh random hash (md5( $email . time() .
// wp_rand() )) in the user's _new_email meta and mailed it. Prove that each
// emailed hash equals that side's stored hash, that newemail is the
// requested address, that the hashes have the md5 shape and differ, then
// replace the target's hash with the reference's in the target's row (JSON,
// SPEC section 5.3) so the database comparison covers every other byte.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('New email contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
if ($mode !== 'prove') { throw new RuntimeException('Unknown new email contract mode'); }
$user = get_user_by('login', $data['login']);
if (!$user) { throw new RuntimeException('New email fixture user'); }
$id = (int) $user->ID;
$c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
$target->set_charset('utf8mb4');
$stored = [
    'reference' => $wpdb->get_var($wpdb->prepare("SELECT meta_value FROM $wpdb->usermeta WHERE user_id = %d AND meta_key = '_new_email'", $id)),
    'wprs' => ($target->query("SELECT meta_value FROM wp_usermeta WHERE user_id = $id AND meta_key = '_new_email'")->fetch_row() ?? [null])[0],
];
$verified = [];
foreach (['reference', 'wprs'] as $side) {
    $value = !is_string($stored[$side]) ? null : ($side === 'reference'
        ? unserialize($stored[$side], ['allowed_classes' => false])
        : json_decode($stored[$side], true));
    $verified[$side] = is_array($value) && array_keys($value) === ['hash', 'newemail']
        && $value['hash'] === $data['hashes'][$side] && $value['newemail'] === $data['email'];
}
$verified['shape'] = (bool) preg_match('/^[0-9a-f]{32}$/', $data['hashes']['reference'])
    && (bool) preg_match('/^[0-9a-f]{32}$/', $data['hashes']['wprs']);
$verified['distinct'] = $data['hashes']['reference'] !== $data['hashes']['wprs'];
$data['verified'] = $verified;
if (is_string($stored['wprs']) && $verified['wprs'] && $verified['shape']) {
    $aligned = str_replace($data['hashes']['wprs'], $data['hashes']['reference'], $stored['wprs']);
    $statement = $target->prepare("UPDATE wp_usermeta SET meta_value=? WHERE user_id=? AND meta_key='_new_email'");
    $statement->bind_param('si', $aligned, $id);
    $statement->execute();
}
file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
chmod($file, 0600);
