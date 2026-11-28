<?php
// Private, disposable-fixture-only XML-RPC contract. Payloads hold per-run
// fixture passwords; never echo them or pass them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') {
    throw new RuntimeException('XML-RPC contract requires the disposable reference');
}
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) {
    file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
    chmod($file, 0600);
};
if ($mode === 'setup') {
    $data['users'] = [];
    $hash = wp_hash_password($data['password']);
    foreach (['administrator', 'editor', 'author', 'contributor', 'subscriber'] as $role) {
        $user = get_user_by('login', 'wprs_' . $role);
        if (!$user) {
            throw new RuntimeException('Missing role fixture: ' . $role);
        }
        $wpdb->update($wpdb->users, ['user_pass' => $hash], ['ID' => $user->ID]);
        clean_user_cache($user);
        $data['users'][$role] = [
            'id'    => (int) $user->ID,
            'login' => $user->user_login,
            'email' => $user->user_email,
        ];
    }
    $write();
    echo "xmlrpc fixtures prepared\n";
    return;
}
if ($mode === 'before') {
    foreach (($data['case']['options'] ?? []) as $name => $value) {
        update_option($name, $value);
    }
    return;
}
throw new RuntimeException('Unknown xmlrpc contract mode: ' . $mode);
