<?php
// Private, disposable-fixture-only admin email change contract
// (options.php new_admin_email -> update_option_new_admin_email()).
//
// Mode prove: each side stored a fresh random confirmation hash
// (md5( $value . time() . wp_rand() )) in the adminhash option and mailed it.
// Prove that each emailed hash equals that side's stored hash, that the
// stored newemail is the requested address, that the hashes have the md5
// shape and differ, then replace the target's hash with the reference's in
// the target's row (stored as JSON, SPEC section 5.3) so the database
// comparison covers every other byte.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Admin email contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
$target->set_charset('utf8mb4');
if ($mode !== 'prove') { throw new RuntimeException('Unknown admin email contract mode'); }
$stored = [
    'reference' => $wpdb->get_var("SELECT option_value FROM $wpdb->options WHERE option_name = 'adminhash'"),
    'wprs' => ($target->query("SELECT option_value FROM wp_options WHERE option_name = 'adminhash'")->fetch_row() ?? [null])[0],
];
$verified = [];
foreach (['reference', 'wprs'] as $side) {
    $value = !is_string($stored[$side]) ? null : ($side === 'reference'
        ? unserialize($stored[$side], ['allowed_classes' => false])
        : json_decode($stored[$side], true));
    $verified[$side] = is_array($value) && array_keys($value) === ['hash', 'newemail']
        && $value['hash'] === $data['hashes'][$side] && $value['newemail'] === $data['email'];
}
$verified['shape'] = (bool)preg_match('/^[0-9a-f]{32}$/', $data['hashes']['reference'])
    && (bool)preg_match('/^[0-9a-f]{32}$/', $data['hashes']['wprs']);
$verified['distinct'] = $data['hashes']['reference'] !== $data['hashes']['wprs'];
$data['verified'] = $verified;
if (is_string($stored['wprs']) && $verified['wprs'] && $verified['shape']) {
    $aligned = str_replace($data['hashes']['wprs'], $data['hashes']['reference'], $stored['wprs']);
    $statement = $target->prepare("UPDATE wp_options SET option_value=? WHERE option_name='adminhash'");
    $statement->bind_param('s', $aligned);
    $statement->execute();
}
file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
chmod($file, 0600);
