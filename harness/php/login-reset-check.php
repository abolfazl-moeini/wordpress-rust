<?php
// Private, disposable-fixture-only password reset contract. Payloads hold
// reset keys and passwords; never echo them or pass them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Reset contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
// The administrator's email is admin_email, so wp_password_change_notification
// sends nothing; every other account's reset needs wp_mail, which the port
// refuses explicitly.
$user = get_user_by('login', 'wprs_admin');
if (!$user || 0 !== strcasecmp($user->user_email, get_option('admin_email'))) { throw new RuntimeException('Reset fixture administrator'); }
if ($mode === 'before') {
    $data['login'] = $user->user_login;
    $data['hash'] = COOKIEHASH;
    $key = get_password_reset_key($user);
    if (is_wp_error($key)) { throw new RuntimeException('Reset key generation failed'); }
    $data['key'] = $key;
    $kind = $data['case']['activation'];
    if ($kind === 'expired') {
        $wpdb->update($wpdb->users, ['user_activation_key' => (time() - 2 * DAY_IN_SECONDS) . ':' . wp_fast_hash($key)], ['ID' => $user->ID]);
    } elseif ($kind === 'no-expiration') {
        $wpdb->update($wpdb->users, ['user_activation_key' => wp_fast_hash($key)], ['ID' => $user->ID]);
    } elseif ($kind === 'none') {
        $wpdb->update($wpdb->users, ['user_activation_key' => ''], ['ID' => $user->ID]);
    }
    clean_user_cache($user->ID);
    $write();
    return;
}
if ($mode === 'canonicalize') {
    // Both sides stored a fresh salted hash of the (slashed) new password:
    // prove each verifies, then align the target's hash to the reference's
    // so the full-database comparison covers every other column.
    require_once __DIR__ . '/stored-values.php';
    $c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
    mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
    $target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
    $target->set_charset('utf8mb4');
    $id = (int)$user->ID;
    $reference_hash = $wpdb->get_var($wpdb->prepare("SELECT user_pass FROM $wpdb->users WHERE ID = %d", $id));
    $target_hash = $target->query("SELECT user_pass FROM wp_users WHERE ID = $id")->fetch_row()[0];
    $password = $data['case']['password'];
    $data['verified'] = [
        'reference' => wp_check_password($password, $reference_hash, $id),
        'wprs' => wp_check_password($password, $target_hash, $id),
        'distinct' => $reference_hash !== $target_hash,
    ];
    $statement = $target->prepare('UPDATE wp_users SET user_pass=? WHERE ID=?');
    $statement->bind_param('si', $reference_hash, $id);
    $statement->execute();
    $write();
    return;
}
throw new RuntimeException('Unknown reset contract mode');
